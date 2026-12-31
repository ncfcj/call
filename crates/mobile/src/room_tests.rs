//! Duas pessoas numa sala de verdade, com um Nexus em 127.0.0.1. O microfone e a caixa são os
//! próprios testes.

use std::time::{SystemTime, UNIX_EPOCH};

use call_core::level_db;
use call_voice::{FRAME, RATE};
use nexus_cliente::{ParticipanteId, TipoDePublicacao};
use nexus_proto::token::{Permissao, assinar};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::*;
use crate::video::Video;

const SECRET: &[u8] = b"segredo-de-teste-com-mais-de-32-caracteres";

async fn nexus() -> String {
    let server = nexus_sfu::iniciar(nexus_sfu::Configuracao {
        http: "127.0.0.1:0".parse().unwrap(),
        udp: "127.0.0.1:0".parse().unwrap(),
        udp_anunciado: None,
        stun: None,
        ips_locais: Vec::new(),
        segredo: SECRET.to_vec(),
        url_dos_avisos: None,
    })
    .await
    .unwrap();
    format!("ws://{}/rtc", server.http)
}

fn token(name: &str) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let permission = Permissao {
        identidade: name.into(),
        nome: name.into(),
        sala: "sala".into(),
        publicar: true,
        expira: now + 600,
    };
    assinar(&permission, SECRET)
}

struct Person {
    name: &'static str,
    phone: Phone,
    mic: Capture,
    speaker: Playback,
    tx: UnboundedSender<RoomEvent>,
    events: UnboundedReceiver<RoomEvent>,
}

impl Person {
    fn new(name: &'static str) -> Self {
        let phone = Phone::default();
        phone.tune(&Tuning { mic_open: true, ..Tuning::default() });
        let mic = phone.line.microphone(false).unwrap();
        let speaker = phone.line.speaker(1).unwrap();
        let (tx, events) = unbounded_channel();
        Self { name, phone, mic, speaker, tx, events }
    }

    async fn enter(&mut self, url: &str) {
        let (client, news) = enter(url.to_owned(), token(self.name)).await.unwrap();
        let tx = self.tx.clone();
        self.phone.enter(self.name.into(), client, news, move |event| {
            let _ = tx.send(event);
        });
        self.until(|e| *e == RoomEvent::Joined).await;
    }

    async fn until(&mut self, f: impl Fn(&RoomEvent) -> bool) -> RoomEvent {
        let wait = async {
            loop {
                let event = self.events.recv().await.unwrap();
                if f(&event) {
                    return event;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(10), wait).await.expect("o aviso não chegou")
    }

    async fn sees(&mut self, names: &[&str]) {
        self.until(|e| match e {
            RoomEvent::People(people) => {
                people.iter().map(|p| p.nome.as_str()).eq(names.iter().copied())
            }
            _ => false,
        })
        .await;
    }
}

/// `from` fala um tom por 1,5 s; devolve o nível, em dB, do que `to` toca no fim.
async fn talk(from: &mut Person, to: &mut Person) -> f32 {
    let mut clock = tokio::time::interval(Duration::from_millis(20));
    let mut heard = Vec::new();
    for n in 0..75 {
        clock.tick().await;
        #[allow(clippy::cast_precision_loss)]
        let tone: Vec<f32> = (n * FRAME..(n + 1) * FRAME)
            .map(|i| 0.5 * (i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin())
            .collect();
        from.mic.push(&tone);
        let mut played = vec![0.0; FRAME];
        to.speaker.fill(&mut played, |s| s);
        heard.extend(played);
    }
    level_db(&heard[FRAME * 50..])
}

/// O tom de 0,5 tem -9 dB.
fn loud(level: f32) -> bool {
    (level + 9.0).abs() < 1.5
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_voice_goes_through_and_survives_a_new_connection() {
    let url = nexus().await;
    let (mut ana, mut bia) = (Person::new("ana"), Person::new("bia"));
    ana.enter(&url).await;
    bia.enter(&url).await;
    ana.sees(&["bia"]).await;
    let level = talk(&mut ana, &mut bia).await;
    assert!(loud(level), "{level} dB");
    let speaking = |who: &str| RoomEvent::Speaking(HashSet::from([who.to_owned()]));
    bia.until(|e| *e == speaking("ana")).await;
    ana.until(|e| *e == speaking("ana")).await;

    // A rede da Ana mudou: a conexão nova toma o lugar da antiga, que sai calada.
    ana.enter(&url).await;
    let level = talk(&mut ana, &mut bia).await;
    assert!(loud(level), "depois da troca, {level} dB");
    let level = talk(&mut bia, &mut ana).await;
    assert!(loud(level), "a volta, {level} dB");
    while let Ok(event) = ana.events.try_recv() {
        assert!(!matches!(event, RoomEvent::Removed(_) | RoomEvent::Lost), "{event:?}");
        if let RoomEvent::People(people) = event {
            assert!(people.iter().all(|p| p.nome == "bia"), "a conexão antiga dela: {people:?}");
        }
    }

    // O mudo cala, e o volume vale por pessoa.
    ana.phone.tune(&Tuning::default());
    let level = talk(&mut ana, &mut bia).await;
    assert!(level < -60.0, "muda, {level} dB");
    ana.phone.tune(&Tuning { mic_open: true, ..Tuning::default() });
    bia.phone.tune(&Tuning { silent: true, ..Tuning::default() });
    let level = talk(&mut ana, &mut bia).await;
    assert!(level < -90.0, "ensurdecida, {level} dB");

    ana.phone.close();
    bia.sees(&[]).await;
}

#[test]
fn the_voice_and_the_screen_of_someone_have_separate_volumes() {
    let (phone, bia) = (Phone::default(), ParticipanteId(5));
    phone.tune(&Tuning {
        gains: vec![(bia, 0.5)],
        screen_gains: vec![(bia, 0.3)],
        ..Tuning::default()
    });
    let mixer = lock(&phone.line.sound.mixer);
    assert_eq!((mixer.gains[&bia], mixer.screen_gains[&bia]), (0.5, 0.3));
}

/// Um quadro H.264 de mentira, com o número dele no fim.
fn frame(n: u8, key: bool) -> Vec<u8> {
    let mut data = vec![0, 0, 0, 1, if key { 0x65 } else { 0x41 }];
    data.extend([0xaa; 3000]);
    data.push(n);
    data
}

/// O que chega de `video` durante `time`: o número de cada quadro.
async fn seen(video: &Arc<Video>, time: Duration) -> Vec<u8> {
    let (video, until) = (video.clone(), Instant::now() + time);
    let read = move || {
        std::iter::from_fn(|| (Instant::now() < until).then(|| video.next(50)))
            .flatten()
            .map(|f| *f.data.last().unwrap())
            .collect()
    };
    tokio::task::spawn_blocking(read).await.unwrap()
}

/// O PC da Bia mostra a tela e a câmera. No celular da Ana só chega o que está à vista, começando
/// por um quadro-chave, e continua chegando depois de uma troca de rede.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_what_is_on_the_screen_arrives() {
    let url = nexus().await;
    let mut ana = Person::new("ana");
    ana.enter(&url).await;
    let options =
        Opcoes { url: url.clone(), token: token("bia"), publicar: true, ..Opcoes::default() };
    let (bia, mut news) = Cliente::entrar(options).await.unwrap();
    let (screen, camera) = (bia.publicar_tela(false), bia.publicar_camera());
    let films = tokio::spawn(async move {
        let mut clock = tokio::time::interval(Duration::from_millis(33));
        let (mut screen_key, mut camera_key) = (true, true);
        for n in 0..3000u64 {
            clock.tick().await;
            while let Ok(event) = news.try_recv() {
                screen_key |= matches!(event, Aviso::PodeMostrarTela | Aviso::PedidoDeQuadroChave);
                camera_key |=
                    matches!(event, Aviso::PodeMostrarCamera | Aviso::PedidoDeQuadroChaveDaCamera);
            }
            let time = n * 3000;
            screen.mostrar(frame(1, std::mem::take(&mut screen_key)), time);
            camera.filmar(frame(2, std::mem::take(&mut camera_key)), time);
        }
    });

    // A voz dela pode aparecer antes ou depois.
    let shows = |p: &Participante, kind| p.publicacoes.iter().any(|x| x.tipo == kind);
    let both =
        |p: &Participante| shows(p, TipoDePublicacao::Tela) && shows(p, TipoDePublicacao::Camera);
    ana.until(|e| matches!(e, RoomEvent::People(p) if p.iter().any(both))).await;

    let videos = ana.phone.videos.clone();
    let camera = videos.open("bia".into(), VideoKind::Camera);
    let second = Duration::from_secs(1);
    let got = seen(&camera, second).await;
    assert!(got.len() > 10 && got.iter().all(|n| *n == 2), "a câmera: {got:?}");
    let screen = videos.open("bia".into(), VideoKind::Screen);
    let got = seen(&screen, second).await;
    assert!(got.len() > 10 && got.iter().all(|n| *n == 1), "a tela: {got:?}");

    // Outra imagem da mesma pessoa não depende desta.
    let full = videos.open("bia".into(), VideoKind::Camera);
    drop(camera);
    assert!(seen(&full, second).await.len() > 10, "a câmera em tela cheia");
    ana.enter(&url).await;
    assert!(seen(&screen, second * 2).await.len() > 10, "depois da troca de rede");

    drop((full, screen));
    // Um quadro a caminho ainda segura a imagem por um instante.
    let closed = Instant::now();
    while !videos.nothing_asked() {
        assert!(closed.elapsed() < second, "nada à vista, nada a receber");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    films.abort();
}

/// Filma por `time`, como o Kotlin. Devolve quantos quadros saíram e quantos foram chave.
async fn shoot(film: &Film, time: Duration) -> (u32, u32) {
    let (end, mut sent, mut keys) = (Instant::now() + time, 0, 0);
    while Instant::now() < end {
        if let Some(take) = film.next() {
            film.send(frame(7, take.key));
            sent += 1;
            keys += u32::from(take.key);
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    (sent, keys)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn my_camera_goes_out_only_while_someone_sees_it() {
    let url = nexus().await;
    let (mut ana, mut bia) = (Person::new("ana"), Person::new("bia"));
    ana.enter(&url).await;
    bia.enter(&url).await;
    let film = ana.phone.film.clone();
    let second = Duration::from_secs(1);
    assert_eq!(shoot(&film, second / 5).await, (0, 0), "desligada");

    let on = Tuning { mic_open: true, camera: true, ..Tuning::default() };
    let filming =
        |p: &Participante| p.publicacoes.iter().any(|x| x.tipo == TipoDePublicacao::Camera);
    ana.phone.tune(&on);
    bia.until(|e| matches!(e, RoomEvent::People(p) if p.iter().any(filming))).await;
    shoot(&film, second).await;
    assert_eq!(shoot(&film, second / 2).await.0, 0, "ninguém vê");

    let seen_by_bia = bia.phone.videos.open("ana".into(), VideoKind::Camera);
    let ((sent, keys), got) =
        tokio::join!(shoot(&film, second * 2), seen(&seen_by_bia, second * 2));
    assert!(sent > 20 && keys >= 1, "{sent} quadros, {keys} chave");
    assert!(got.len() > 10 && got.iter().all(|n| *n == 7), "{got:?}");

    // Quem começa a ver no meio precisa de um quadro inteiro.
    drop(seen_by_bia);
    shoot(&film, second / 2).await;
    let seen_by_bia = bia.phone.videos.open("ana".into(), VideoKind::Camera);
    let (_, keys) = shoot(&film, second * 2).await;
    assert!(keys >= 1, "ninguém pediu o quadro-chave");

    // Uma troca de rede: a câmera volta sozinha na conexão nova.
    ana.enter(&url).await;
    let ((_, keys), got) = tokio::join!(shoot(&film, second * 2), seen(&seen_by_bia, second * 2));
    assert!(got.len() > 10 && keys >= 1, "depois da troca: {got:?}");

    ana.phone.tune(&Tuning { camera: false, ..on });
    bia.until(|e| matches!(e, RoomEvent::People(p) if !p.iter().any(filming))).await;
    assert_eq!(shoot(&film, second / 5).await, (0, 0), "desligada de novo");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_people_and_what_they_show() {
    let url = nexus().await;
    let (mut ana, mut bia) = (Person::new("ana"), Person::new("bia"));
    ana.enter(&url).await;
    bia.enter(&url).await;
    let options = Opcoes { url, token: token("caio"), publicar: true, ..Opcoes::default() };
    let (caio, _news) = Cliente::entrar(options).await.unwrap();
    ana.sees(&["bia", "caio"]).await;

    let shows = |screen: bool, camera: bool| {
        move |event: &RoomEvent| {
            let RoomEvent::People(people) = event else { return false };
            let has = |who: &str, kind| {
                people.iter().any(|p| p.nome == who && p.publicacoes.iter().any(|x| x.tipo == kind))
            };
            has("caio", TipoDePublicacao::Tela) == screen
                && has("caio", TipoDePublicacao::Camera) == camera
                && !has("bia", TipoDePublicacao::Tela)
                && !has("bia", TipoDePublicacao::Camera)
        }
    };
    caio.publicar_tela(false);
    ana.until(shows(true, false)).await;
    caio.publicar_camera();
    ana.until(shows(true, true)).await;
    caio.parar_tela();
    ana.until(shows(false, true)).await;
    caio.parar_camera();
    ana.until(shows(false, false)).await;
}

/// A tela e a câmera de alguém só descem para quem pede: sem isso, gastariam os dados à toa.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_video_nobody_asked_for_does_not_come() {
    let url = nexus().await;
    let (_ana, mut news) = enter(url.clone(), token("ana")).await.unwrap();
    let options = Opcoes { url, token: token("bia"), publicar: true, ..Opcoes::default() };
    let (bia, _news) = Cliente::entrar(options).await.unwrap();
    let (screen, camera) = (bia.publicar_tela(false), bia.publicar_camera());
    for n in 0..90 {
        screen.mostrar(frame(1, true), n * 3000);
        camera.filmar(frame(2, true), n * 3000);
        tokio::time::sleep(Duration::from_millis(33)).await;
    }
    while let Ok(event) = news.try_recv() {
        assert!(!matches!(event, Aviso::Tela { .. } | Aviso::Camera { .. }));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_sound_of_the_screen_you_watch_plays() {
    let url = nexus().await;
    let mut ana = Person::new("ana");
    ana.enter(&url).await;
    let options = Opcoes { url, token: token("bia"), publicar: true, ..Opcoes::default() };
    let (bia, _news) = Cliente::entrar(options).await.unwrap();
    let screen = bia.publicar_tela(true);
    let (pcm, frames) = std::sync::mpsc::channel();
    std::thread::spawn(move || call_voice::encode(&frames, |opus, n| screen.tocar(opus, n)));
    let _watching = ana.phone.videos.open("bia".into(), VideoKind::Screen);

    let mut clock = tokio::time::interval(Duration::from_millis(20));
    let mut loudest = f32::MIN;
    for n in 0..150 {
        clock.tick().await;
        #[allow(clippy::cast_precision_loss)]
        let tone = |i: usize| 0.5 * (i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin();
        pcm.send((n * FRAME..(n + 1) * FRAME).map(tone).collect()).unwrap();
        let mut played = vec![0.0; FRAME];
        ana.speaker.fill(&mut played, |s| s);
        loudest = loudest.max(level_db(&played));
    }
    assert!(loudest > -15.0, "{loudest} dB");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn entering_on_another_device_removes_this_one() {
    let url = nexus().await;
    let (mut phone, mut desktop) = (Person::new("ana"), Person::new("ana"));
    phone.enter(&url).await;
    desktop.enter(&url).await;
    phone.until(|e| matches!(e, RoomEvent::Removed(_))).await;
    assert!(!phone.phone.line.sound.can_speak.load(Relaxed));
    assert!(desktop.phone.line.sound.can_speak.load(Relaxed));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn who_enters_takes_nobody_off_the_list() {
    let url = nexus().await;
    let (mut ana, mut bia, mut caio) =
        (Person::new("ana"), Person::new("bia"), Person::new("caio"));
    ana.enter(&url).await;
    bia.enter(&url).await;
    caio.enter(&url).await;
    ana.sees(&["bia", "caio"]).await;
    bia.phone.close();
    ana.sees(&["caio"]).await;
}

/// Um celular que não decodifica tudo a tempo: a voz velha se pula, e a queda que vem atrás dela
/// aparece logo.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn old_voice_does_not_hide_that_the_room_is_gone() {
    let url = nexus().await;
    let mut ana = Person::new("ana");
    let (client, _) = enter(url, token("ana")).await.unwrap();
    let (tx, news) = unbounded_channel();
    tx.send(Aviso::PodeFalar).unwrap();
    // Meia hora de voz esperando: decodificar tudo levaria vários segundos.
    let packet: Arc<[u8]> = Arc::from([0xf8, 0xff, 0xfe]);
    for n in 0..90_000 {
        let (de, dados) = (nexus_cliente::ParticipanteId(9), packet.clone());
        tx.send(Aviso::Voz { de, tempo: n * FRAME as u64, dados }).unwrap();
    }
    tx.send(Aviso::Caiu("caiu".into())).unwrap();
    let events = ana.tx.clone();
    ana.phone.enter("ana".into(), client, news, move |event| {
        let _ = events.send(event);
    });
    let started = Instant::now();
    ana.until(|e| *e == RoomEvent::Lost).await;
    assert!(started.elapsed() < Duration::from_secs(1), "{:?}", started.elapsed());
}

#[tokio::test]
async fn without_a_server_it_says_so() {
    assert!(enter("ws://127.0.0.1:1/rtc".into(), token("ana")).await.is_err());
}

#[test]
fn who_comes_back_shows_up_once() {
    let in_room = |id, who: &str| Participante {
        id: nexus_cliente::ParticipanteId(id),
        identidade: who.to_owned(),
        nome: who.to_owned(),
        publicacoes: Vec::new(),
    };
    let people = [in_room(7, "bia"), in_room(5, "bia"), in_room(6, "eu"), in_room(8, "caio")];
    let ids: Vec<_> = others(&people, "eu").iter().map(|p| p.id.0).collect();
    assert_eq!(ids, [7, 8]);
}
