//! A chamada pelo app inteiro, com o servidor do Call e um Nexus de verdade em 127.0.0.1.

use call_mobile::view::{Call, CallPhase};
use call_server::nexus::Nexus;

use super::*;

const SECRET: &str = "segredo-de-teste-com-mais-de-32-caracteres";

async fn server(db: PgPool) -> Server {
    let sfu = nexus_sfu::iniciar(nexus_sfu::Configuracao {
        http: "127.0.0.1:0".parse().unwrap(),
        udp: "127.0.0.1:0".parse().unwrap(),
        udp_anunciado: None,
        stun: None,
        ips_locais: Vec::new(),
        segredo: SECRET.into(),
        url_dos_avisos: None,
    })
    .await
    .unwrap();
    let url = format!("ws://{}/rtc", sfu.http);
    let mut nexus = Nexus::new(url.clone(), SECRET);
    nexus.interno = url;
    Server::with(db, "127.0.0.1:0".parse().unwrap(), |s| {
        s.rooms = Arc::new(nexus.clone());
        s.nexus = Some(Arc::new(nexus));
    })
    .await
}

impl Device {
    /// Espera a chamada ficar como `f` quer.
    async fn in_call(&self, what: &str, f: impl Fn(&Call) -> bool) {
        self.until(what, |a| a.call().is_some_and(|c| f(&c))).await;
    }

    async fn rings(&self, name: &str) {
        self.until("tocar", |a| a.ringing().is_some_and(|p| p.name == name)).await;
    }

    async fn talks_with(&self, name: &str) {
        self.in_call(name, |c| {
            c.phase == CallPhase::Live && c.people.get(1).is_some_and(|p| p.name == name)
        })
        .await;
    }

    async fn out_of_call(&self) {
        self.until("sair da chamada", |a| a.call().is_none()).await;
    }
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn two_friends_call_each_other(db: PgPool) {
    let server = server(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;

    ana.app.place_call(&channel);
    assert_eq!(ana.app.call().unwrap().phase, CallPhase::Outgoing);
    bia.rings("ANA").await;
    // Atende com o app fora da tela: a conexão com o servidor fica de pé até desligar.
    bia.app.back();
    bia.app.accept_call();
    ana.talks_with("BIA").await;
    bia.talks_with("ANA").await;
    assert!(ana.app.call().unwrap().since_ms.is_some());

    // A rede da Bia mudou no meio.
    bia.app.network_up();
    tokio::time::sleep(Duration::from_secs(1)).await;
    ana.talks_with("BIA").await;
    bia.talks_with("ANA").await;

    ana.app.hang_up();
    assert!(ana.app.call().is_none());
    bia.out_of_call().await;
    assert_eq!(ana.notices(), [""; 0]);

    // Desligou, e o app da Bia segue fora da tela: o próximo toque é com ele aberto.
    bia.app.front();
    bia.online().await;
    ana.app.place_call(&channel);
    bia.rings("ANA").await;
    bia.app.decline_call();
    ana.out_of_call().await;
    assert_eq!(ana.notices(), ["BIA recusou a chamada."]);
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn a_voice_channel_shows_who_is_in_it(db: PgPool) {
    let server = server(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    Device::registered(&server, "caio").await;
    let desktop = server.desktop("caio").await;
    let guild = desktop.create_guild("Turma").await.unwrap();
    let voice = CreateChannelRequest { name: "Sala".into(), kind: ChannelKind::Voice };
    let voice = desktop.create_channel(guild.id, &voice).await.unwrap().id.to_string();
    let invite =
        CreateInviteRequest { expires_in: InviteDuration::OneHour, max_uses: None, note: None };
    let invite = desktop.create_invite(guild.id, &invite).await.unwrap();
    let guild = guild.id.to_string();
    for device in [&ana, &bia] {
        device.app.join_guild(invite.code.clone()).await.unwrap();
        device.until("o canal", |a| a.guild(&guild).is_some_and(|g| !g.voice.is_empty())).await;
        device.app.join_voice(&voice);
    }
    ana.talks_with("BIA").await;
    bia.talks_with("ANA").await;
    let shown = ana.app.call().unwrap();
    assert_eq!((shown.title.as_str(), shown.place.as_str()), ("Sala", "Turma"));

    bia.app.toggle_mute();
    ana.in_call("o mudo da Bia", |c| c.people.get(1).is_some_and(|p| p.muted)).await;
    let id = ana.app.call().unwrap().people[1].id.clone();
    ana.app.set_volume(&id, 30);
    ana.app.set_screen_volume(&id, 60);
    assert_eq!(ana.app.call().unwrap().people[1].volume, 30);
    ana.app.hang_up();
    bia.in_call("a Ana sair", |c| c.people.len() == 1).await;

    // Os volumes ficam guardados no celular.
    let ana = ana.reopen(&server);
    ana.online().await;
    ana.until("o canal", |a| a.guild(&guild).is_some_and(|g| !g.voice.is_empty())).await;
    ana.app.join_voice(&voice);
    ana.in_call("a Bia", |c| {
        c.people.get(1).is_some_and(|p| (p.volume, p.screen_volume) == (30, 60))
    })
    .await;
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn a_call_the_server_refuses_ends_with_the_reason(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;
    // Sem o Nexus, a sala não abre.
    ana.app.place_call(&channel);
    bia.rings("ANA").await;
    bia.app.accept_call();
    ana.out_of_call().await;
    bia.out_of_call().await;
    assert!(!ana.notices().is_empty());
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn the_sound_choices_stay_on_the_phone(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    assert!(!ana.app.own_cleaning());
    assert!(!ana.app.video_on_mobile());
    ana.app.set_own_cleaning(true);
    ana.app.set_video_on_mobile(true);
    let ana = ana.reopen(&server);
    assert!(ana.app.own_cleaning());
    assert!(ana.app.video_on_mobile());
}
