//! A conexão com o servidor, que no celular dorme e acorda.
//!
//! Com o app atrás de outro, o Android congela o processo, então a conexão fecha sozinha depois
//! de um tempo e volta quando o app aparece. E uma rede que some não avisa: cada sinal enviado
//! espera uma resposta, e o silêncio derruba a conexão para abrir outra.

use std::time::{Duration, SystemTime};

use api_client::{ApiClient, ws::WsError};
use call_core::Backoff;
use futures::{SinkExt, StreamExt};
use proto::{ClientEvent, ServerEvent, User};
use tokio::{
    sync::mpsc::UnboundedReceiver,
    time::{Instant, sleep_until, timeout},
};

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A sessão salva ainda vale, e é desta pessoa.
    Me(User),
    /// Chegou o `HELLO`: dá para mandar eventos.
    Connected,
    Server(ServerEvent),
    /// Tentando conectar agora.
    Connecting,
    /// Caiu; tenta de novo em `in_secs`.
    Waiting {
        in_secs: u32,
    },
    /// O servidor recusou a sessão.
    SignedOut,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Send(ClientEvent),
    /// O app apareceu.
    Front,
    /// O app foi para trás de outro.
    Back,
    /// A rede mudou: confere já se a conexão ainda vive.
    NetworkChanged,
}

#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// Para conectar, do ticket ao `HELLO`.
    pub open: Duration,
    /// Sem resposta a um sinal por este tempo, a conexão morreu.
    pub answer: Duration,
    /// Quanto a conexão ainda dura com o app atrás de outro.
    pub back: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            open: Duration::from_secs(20),
            answer: Duration::from_secs(10),
            back: Duration::from_secs(30),
        }
    }
}

/// Por que a conexão acabou.
enum End {
    Lost,
    /// O app está atrás de outro há tempo demais.
    Asleep,
    SignedOut,
    /// Quem comanda foi embora.
    Closed,
}

/// Mantém a conexão até a sessão acabar ou `commands` fechar.
pub async fn run(
    api: ApiClient,
    mut commands: UnboundedReceiver<Command>,
    timing: Timing,
    out: impl Fn(Event),
) {
    let mut backoff = Backoff::new();
    let mut front = true;
    loop {
        out(Event::Connecting);
        match connection(&api, &mut commands, timing, &mut front, &mut backoff, &out).await {
            End::Lost => {
                let wait = backoff.next_delay(jitter());
                out(Event::Waiting { in_secs: whole_secs(wait) });
                let until = Instant::now() + wait;
                loop {
                    tokio::select! {
                        () = sleep_until(until) => break,
                        command = commands.recv() => match command {
                            // A pessoa ou o Android dizem que vale tentar já.
                            Some(command @ (Command::Front | Command::NetworkChanged)) => {
                                front |= command == Command::Front;
                                backoff.reset();
                                break;
                            }
                            Some(Command::Back) => front = false,
                            Some(Command::Send(_)) => {}
                            None => return,
                        }
                    }
                }
            }
            End::Asleep => loop {
                match commands.recv().await {
                    Some(Command::Front) => {
                        front = true;
                        backoff.reset();
                        break;
                    }
                    Some(_) => {}
                    None => return,
                }
            },
            End::SignedOut => {
                out(Event::SignedOut);
                return;
            }
            End::Closed => return,
        }
    }
}

async fn connection(
    api: &ApiClient,
    commands: &mut UnboundedReceiver<Command>,
    timing: Timing,
    front: &mut bool,
    backoff: &mut Backoff,
    out: &impl Fn(Event),
) -> End {
    let opening = Instant::now();
    let open = async {
        // Ao abrir o app, há só o cookie salvo.
        if !api.signed_in() {
            out(Event::Me(api.refresh().await?));
        }
        api_client::ws::connect(api).await
    };
    let (sink, mut events) = match timeout(timing.open, open).await {
        Ok(Ok(halves)) => halves,
        Ok(Err(WsError::Api(err))) if err.is_unauthorized() => return End::SignedOut,
        Ok(Err(_)) | Err(_) => return End::Lost,
    };
    let mut sink = Box::pin(sink);
    let mut every = None;
    let mut beat_at = None;
    // Até quando a próxima mensagem do servidor precisa chegar. Vale também para o `HELLO`.
    let mut answer_by = Some(opening + timing.open);
    let mut sleep_at = (!*front).then(|| Instant::now() + timing.back);
    loop {
        let mut beat = false;
        tokio::select! {
            event = events.next() => {
                let Some(event) = event else { return End::Lost };
                answer_by = None;
                if let ServerEvent::Hello { heartbeat_interval_ms, .. } = &event {
                    let interval = Duration::from_millis(*heartbeat_interval_ms);
                    every = Some(interval);
                    beat_at = Some(Instant::now() + interval);
                    backoff.reset();
                    out(Event::Connected);
                }
                out(Event::Server(event));
            }
            command = commands.recv() => match command {
                Some(Command::Send(event)) => {
                    if sink.send(event).await.is_err() {
                        return End::Lost;
                    }
                }
                Some(Command::Front) => {
                    *front = true;
                    sleep_at = None;
                    beat = true;
                }
                Some(Command::NetworkChanged) => beat = true,
                Some(Command::Back) => {
                    *front = false;
                    sleep_at = Some(Instant::now() + timing.back);
                }
                None => return End::Closed,
            },
            () = at(beat_at) => beat = true,
            () = at(answer_by) => return End::Lost,
            () = at(sleep_at) => return End::Asleep,
        }
        // Antes do `HELLO` não há sinal a mandar: ele mesmo é a resposta esperada.
        if beat && let Some(every) = every {
            if sink.send(ClientEvent::Heartbeat).await.is_err() {
                return End::Lost;
            }
            beat_at = Some(Instant::now() + every);
            answer_by.get_or_insert(Instant::now() + timing.answer);
        }
    }
}

/// Na hora marcada; sem hora, nunca.
async fn at(when: Option<Instant>) {
    match when {
        Some(when) => sleep_until(when).await,
        None => std::future::pending().await,
    }
}

fn whole_secs(wait: Duration) -> u32 {
    u32::try_from(wait.as_nanos().div_ceil(1_000_000_000)).unwrap_or(u32::MAX)
}

/// De 0.0 a 1.0, para os apps não voltarem todos no mesmo instante. Não precisa ser aleatório de
/// verdade.
fn jitter() -> f64 {
    let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    f64::from(nanos.subsec_nanos()) / 1e9
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_countdown_rounds_up() {
        assert_eq!(whole_secs(Duration::from_millis(1000)), 1);
        assert_eq!(whole_secs(Duration::from_nanos(1_000_000_001)), 2);
    }

    #[test]
    fn the_jitter_varies_within_its_range() {
        let seen: Vec<_> = (0..50)
            .map(|_| {
                std::thread::sleep(Duration::from_micros(50));
                jitter()
            })
            .collect();
        assert!(seen.iter().all(|j| (0.0..1.0).contains(j)));
        assert!(seen.iter().any(|j| *j != seen[0]));
    }
}
