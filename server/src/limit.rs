//! Limite de requisições por IP (rotas sem login) e por usuário (rotas com login).
//!
//! shortcut: em memória, some num restart e vale por instância; trocar por Redis se houver 2 servidores.

use std::{
    collections::HashMap,
    hash::Hash,
    net::{IpAddr, Ipv6Addr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{HeaderMap, HeaderName, request::Parts},
};
use proto::{UserId, soundboard::PLAY_EVERY_SECS};

use crate::{
    error::{AppError, AppResult},
    state::AppState,
};

/// A partir deste tamanho, cada checagem limpa antes as chaves que já não limitam nada.
const PURGE_AT: usize = 10_000;

/// `burst` requisições de uma vez; depois, uma a cada `interval` (algoritmo GCRA).
pub struct RateLimit<K> {
    burst: u32,
    interval: Duration,
    /// Quando o saldo de cada chave volta a ficar cheio.
    full_at: Mutex<HashMap<K, Instant>>,
}

impl<K: Eq + Hash> RateLimit<K> {
    fn new(burst: u32, interval: Duration) -> Self {
        Self { burst, interval, full_at: Mutex::default() }
    }

    /// Conta uma requisição de `key`, ou recusa com `429`.
    pub fn check(&self, key: K) -> AppResult<()> {
        self.check_at(key, Instant::now())
    }

    fn check_at(&self, key: K, now: Instant) -> AppResult<()> {
        let mut full_at = self.full_at.lock().unwrap();
        if full_at.len() >= PURGE_AT {
            full_at.retain(|_, at| *at > now);
        }
        let at = full_at.get(&key).map_or(now, |at| now.max(*at)) + self.interval;
        let excess = at.duration_since(now).saturating_sub(self.interval * self.burst);
        if !excess.is_zero() {
            // Arredonda para cima, em segundos inteiros.
            return Err(AppError::RateLimited { retry_after: excess.as_millis().div_ceil(1000) });
        }
        full_at.insert(key, at);
        Ok(())
    }

    /// Zera o saldo de `key`. Para o login: um acerto limpa a conta, então tentar a senha errada
    /// não tranca quem sabe a senha, e as tentativas só se acumulam contra quem erra.
    pub fn clear(&self, key: &K) {
        self.full_at.lock().unwrap().remove(key);
    }
}

pub struct Limits {
    pub login: RateLimit<IpAddr>,
    /// Tentativas de login na mesma conta, de qualquer IP: sem isto, quem tem muitos IPs testa
    /// senhas de uma conta-alvo sem travar. Um acerto zera o saldo (ver [`RateLimit::clear`]).
    pub login_account: RateLimit<String>,
    pub register: RateLimit<IpAddr>,
    /// Conferir um código do e-mail ou pedir outro.
    pub code: RateLimit<IpAddr>,
    /// E-mails que qualquer um faz o servidor mandar, sem conta: cadastro e senha esquecida.
    pub code_ip: RateLimit<IpAddr>,
    /// Os mesmos, por endereço digitado, para ninguém encher a caixa de outra pessoa.
    pub code_address: RateLimit<String>,
    /// Os mesmos, somando todo mundo: o plano grátis manda 100 e-mails por dia, e o cadastro não
    /// pode gastar os de quem quer entrar.
    pub code_anonymous: RateLimit<()>,
    /// Códigos para entrar e para confirmar o e-mail, por conta.
    pub code_account: RateLimit<String>,
    pub refresh: RateLimit<IpAddr>,
    /// Sinalizações abertas com o Nexus, que só conferem o token na primeira mensagem.
    pub nexus_rtc: RateLimit<IpAddr>,
    pub ws_ticket: RateLimit<UserId>,
    pub message: RateLimit<UserId>,
    pub voice_token: RateLimit<UserId>,
    /// Eventos do WebSocket que consultam o banco (`SUBSCRIBE`, `TYPING_START` e
    /// `VOICE_STATE_UPDATE`), somando todas as conexões do usuário.
    pub ws_event: RateLimit<UserId>,
    /// Pedidos de amizade, para ninguém varrer os nomes de usuário nem insistir com alguém.
    pub friend_request: RateLimit<UserId>,
    /// Criar servidores: 10 por hora.
    pub guild_create: RateLimit<UserId>,
    /// Criar canais, somando todos os servidores da pessoa: 30 por hora.
    pub channel_create: RateLimit<UserId>,
    /// Gerar convites, somando todos os servidores da pessoa.
    pub invite_create: RateLimit<UserId>,
    /// Trocar o som de entrada ou de saída: 10 por hora.
    pub user_sound: RateLimit<UserId>,
    /// Trocar ou tirar a foto de perfil ou o banner: 10 por hora.
    pub avatar: RateLimit<UserId>,
    /// Baixar fotos. Folga para o app, que pede de uma vez as de um servidor que abriu.
    pub avatar_download: RateLimit<UserId>,
    /// Enviar imagens para as mensagens: 20 de uma vez, e depois uma a cada 30 s.
    pub image: RateLimit<UserId>,
    /// Baixar miniaturas. Folga para o app, que pede de uma vez as da conversa que abriu.
    pub image_thumb: RateLimit<UserId>,
    /// Abrir imagens inteiras, de até 10 MB.
    pub image_download: RateLimit<UserId>,
    /// Mudar os textos do perfil.
    pub profile: RateLimit<UserId>,
    /// Trocar o nome exibido, o `@` ou o login: 10 por hora.
    pub names: RateLimit<UserId>,
    /// Trocar o status; cada troca vai a todos que veem a pessoa.
    pub status: RateLimit<UserId>,
    /// Adicionar um som ao quadro de áudios: 10 por hora.
    pub guild_sound: RateLimit<UserId>,
    /// Tocar um som do quadro: um a cada [`PLAY_EVERY_SECS`].
    pub sound_play: RateLimit<UserId>,
    /// Enviar uma música: a biblioteca inteira de uma vez, e depois uma por minuto.
    pub music_track: RateLimit<UserId>,
    /// Mandar no player de música.
    pub music_command: RateLimit<UserId>,
    /// Flashbangs em cada pessoa (a chave é quem recebe): uma a cada 20 s.
    pub flashbang: RateLimit<UserId>,
    /// Baixar arquivo (música em pedaços, sons, quadro de áudios, flashbang). Folga alta para
    /// quem entra num servidor (baixa vários sons de uma vez) e para a música tocando; o teto
    /// corta é a repetição sem fim, que puxaria gigabytes do banco e da banda.
    pub download: RateLimit<UserId>,
}

impl Default for Limits {
    fn default() -> Self {
        let secs = Duration::from_secs;
        Self {
            login: RateLimit::new(10, secs(6)),
            login_account: RateLimit::new(10, secs(30)),
            register: RateLimit::new(10, secs(30)),
            code: RateLimit::new(20, secs(3)),
            code_ip: RateLimit::new(8, secs(3600)),
            code_address: RateLimit::new(3, secs(7200)),
            code_anonymous: RateLimit::new(30, secs(2700)),
            // Com a senha certa, um ladrão tem 5 palpites por código: o intervalo segura o total.
            code_account: RateLimit::new(5, secs(1800)),
            refresh: RateLimit::new(30, secs(2)),
            // Folga para uma casa inteira: com a sinalização caída, cada app tenta a cada 2 s.
            nexus_rtc: RateLimit::new(60, Duration::from_millis(500)),
            ws_ticket: RateLimit::new(30, secs(2)),
            message: RateLimit::new(10, secs(1)),
            voice_token: RateLimit::new(10, secs(6)),
            // Folga para o app, que manda um SUBSCRIBE por servidor ao conectar.
            ws_event: RateLimit::new(60, Duration::from_millis(250)),
            friend_request: RateLimit::new(10, secs(30)),
            guild_create: RateLimit::new(10, secs(360)),
            channel_create: RateLimit::new(30, secs(120)),
            invite_create: RateLimit::new(10, secs(30)),
            user_sound: RateLimit::new(10, secs(360)),
            avatar: RateLimit::new(10, secs(360)),
            avatar_download: RateLimit::new(300, Duration::from_millis(200)),
            image: RateLimit::new(20, secs(30)),
            image_thumb: RateLimit::new(300, Duration::from_millis(200)),
            image_download: RateLimit::new(30, secs(2)),
            profile: RateLimit::new(10, secs(30)),
            names: RateLimit::new(10, secs(360)),
            status: RateLimit::new(10, secs(5)),
            guild_sound: RateLimit::new(10, secs(360)),
            sound_play: RateLimit::new(1, secs(PLAY_EVERY_SECS)),
            music_track: RateLimit::new(100, secs(60)),
            music_command: RateLimit::new(20, Duration::from_millis(500)),
            flashbang: RateLimit::new(1, secs(20)),
            download: RateLimit::new(120, Duration::from_millis(250)),
        }
    }
}

/// IP de quem chamou, como chave de limite.
pub struct ClientIp(pub IpAddr);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let ConnectInfo(peer) = ConnectInfo::<SocketAddr>::from_request_parts(parts, state)
            .await
            .map_err(|err| AppError::Internal(err.into()))?;
        Ok(Self(client_ip(peer.ip(), &parts.headers, state.client_ip_header.as_ref())))
    }
}

/// Com `trusted` (`CLIENT_IP_HEADER`), vale esse header: só ligue atrás de um proxy que sempre o
/// sobrescreve. Sem ele, o `X-Forwarded-For` só vale quando a conexão vem do Caddy, na mesma
/// máquina; de fora, qualquer um o inventaria. Vale o último valor, o único que o Caddy escreveu.
fn client_ip(peer: IpAddr, headers: &HeaderMap, trusted: Option<&HeaderName>) -> IpAddr {
    let forwarded = headers
        .get_all(trusted.map_or("x-forwarded-for", HeaderName::as_str))
        .iter()
        .next_back()
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit(',').next())
        .and_then(|v| v.trim().parse().ok());
    let ip = match forwarded {
        Some(ip) if trusted.is_some() || peer.to_canonical().is_loopback() => ip,
        _ => peer,
    };
    match ip.to_canonical() {
        // Uma conexão IPv6 doméstica tem um /64 inteiro: trocar de endereço nele não zera o limite.
        IpAddr::V6(v6) if !v6.is_loopback() => {
            let [a, b, c, d, ..] = v6.segments();
            Ipv6Addr::new(a, b, c, d, 0, 0, 0, 0).into()
        }
        ip => ip,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEC: Duration = Duration::from_secs(1);

    fn retry_after(result: AppResult<()>) -> u128 {
        match result {
            Err(AppError::RateLimited { retry_after }) => retry_after,
            other => panic!("esperava RateLimited, veio {other:?}"),
        }
    }

    #[test]
    fn burst_then_one_per_interval() {
        let limit = RateLimit::new(3, SEC * 2);
        let t0 = Instant::now();
        for _ in 0..3 {
            limit.check_at("a", t0).unwrap();
        }
        assert_eq!(retry_after(limit.check_at("a", t0)), 2);
        assert_eq!(retry_after(limit.check_at("a", t0 + SEC / 2)), 2, "1,5 s arredonda para cima");
        limit.check_at("b", t0).unwrap();

        limit.check_at("a", t0 + SEC * 2).unwrap();
        assert_eq!(retry_after(limit.check_at("a", t0 + SEC * 2)), 2, "só repôs uma");
        // Parado, o saldo enche até o burst e não passa dele.
        for _ in 0..3 {
            limit.check_at("a", t0 + SEC * 100).unwrap();
        }
        retry_after(limit.check_at("a", t0 + SEC * 100));
    }

    #[test]
    fn clearing_a_key_restores_the_full_burst() {
        let limit = RateLimit::new(3, SEC * 2);
        let t0 = Instant::now();
        for _ in 0..3 {
            limit.check_at("a", t0).unwrap();
        }
        retry_after(limit.check_at("a", t0)); // esgotado
        limit.clear(&"a"); // um acerto
        for _ in 0..3 {
            limit.check_at("a", t0).unwrap(); // o burst voltou inteiro
        }
        retry_after(limit.check_at("a", t0));
    }

    #[test]
    fn idle_keys_are_forgotten() {
        let limit = RateLimit::new(1, SEC);
        let t0 = Instant::now();
        for key in 0..PURGE_AT - 1 {
            limit.check_at(key, t0).unwrap();
        }
        limit.check_at(PURGE_AT - 1, t0 + SEC).unwrap();
        assert_eq!(limit.full_at.lock().unwrap().len(), PURGE_AT, "abaixo do limite não limpa");
        limit.check_at(PURGE_AT, t0 + SEC).unwrap();
        assert_eq!(limit.full_at.lock().unwrap().len(), 2, "ficam só as que ainda limitam");
    }

    fn ip(peer: &str, forwarded: &[&str]) -> String {
        let mut headers = HeaderMap::new();
        for value in forwarded {
            headers.append("x-forwarded-for", value.parse().unwrap());
        }
        client_ip(peer.parse().unwrap(), &headers, None).to_string()
    }

    #[test]
    fn forwarded_header_counts_only_from_the_local_proxy() {
        for proxy in ["127.0.0.1", "::1", "::ffff:127.0.0.1"] {
            assert_eq!(ip(proxy, &["203.0.113.7"]), "203.0.113.7", "{proxy}");
        }
        assert_eq!(ip("198.51.100.1", &["203.0.113.7"]), "198.51.100.1");
        assert_eq!(ip("127.0.0.1", &["1.1.1.1, 203.0.113.7"]), "203.0.113.7");
        assert_eq!(ip("127.0.0.1", &["1.1.1.1", "203.0.113.7"]), "203.0.113.7");
        assert_eq!(ip("127.0.0.1", &["lixo"]), "127.0.0.1");
        assert_eq!(ip("::1", &[]), "::1");
    }

    #[test]
    fn a_trusted_header_counts_from_any_peer_and_replaces_x_forwarded_for() {
        let trusted = HeaderName::from_static("cf-connecting-ip");
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "1.1.1.1".parse().unwrap());
        let ip = |peer: &str, headers: &HeaderMap| {
            client_ip(peer.parse().unwrap(), headers, Some(&trusted)).to_string()
        };
        assert_eq!(ip("10.0.0.1", &headers), "10.0.0.1");
        assert_eq!(ip("127.0.0.1", &headers), "127.0.0.1");
        headers.insert("cf-connecting-ip", "203.0.113.7".parse().unwrap());
        assert_eq!(ip("10.0.0.1", &headers), "203.0.113.7");
    }

    #[test]
    fn ipv6_counts_per_64_prefix() {
        assert_eq!(ip("2001:db8:1:2:3:4:5:6", &[]), "2001:db8:1:2::");
        assert_eq!(ip("::ffff:203.0.113.7", &[]), "203.0.113.7");
    }
}
