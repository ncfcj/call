//! Testes de integração da música na sala: a biblioteca do servidor e os comandos do player.

mod common;

use std::time::Duration;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use call_server::{music, state::AppState};
use common::{invite_path, register, router, state};
use http_body_util::BodyExt;
use proto::{
    ChannelId, GuildId, MusicCommand, MusicPlayer, MusicTrack, RoomMusic, ServerEvent, TrackId,
    UserId, Video,
    music::{CHUNK_PACKETS, MAX_PACKETS, MAX_TRACKS, PACKET_BYTES, PACKET_TOC},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

struct User {
    token: String,
    id: UserId,
}

struct Setup {
    app: Router,
    state: AppState,
    db: PgPool,
    guild: GuildId,
    voice: ChannelId,
    /// A dona, dois membros e alguém de fora.
    ana: User,
    bia: User,
    caio: User,
    eve: User,
}

fn uuid(value: &Value) -> Uuid {
    value.as_str().unwrap().parse().unwrap()
}

/// Uma faixa de `packets` pacotes. O segundo byte de cada um é o número dele, para o teste saber
/// que pedaço veio.
#[allow(clippy::cast_possible_truncation)]
fn audio(packets: u32) -> Vec<u8> {
    (0..packets)
        .flat_map(|n| {
            let mut packet = [0; PACKET_BYTES];
            (packet[0], packet[1]) = (PACKET_TOC, n as u8);
            packet
        })
        .collect()
}

async fn setup(db: PgPool) -> Setup {
    let state = state(db.clone());
    let app = router(state.clone());
    let user = async |name| {
        let body = register(&app, name).await.body;
        let token = body["access_token"].as_str().unwrap().to_owned();
        User { token, id: UserId(uuid(&body["user"]["id"])) }
    };
    let (ana, bia, caio, eve) =
        (user("ana").await, user("bia").await, user("caio").await, user("eve").await);
    let rest = async |u: &User, method, uri: &str, body| {
        common::call(&app, method, uri, body, Some(&u.token), None).await.body
    };
    let guild = rest(&ana, "POST", "/guilds", Some(json!({"name": "Amigos"}))).await;
    let invite = invite_path(&app, &ana.token, &guild).await;
    for u in [&bia, &caio] {
        rest(u, "POST", &invite, None).await;
    }
    let guild = GuildId(uuid(&guild["id"]));
    let channels = rest(&ana, "GET", &format!("/guilds/{guild}/channels"), None).await;
    let voice = channels.as_array().unwrap().iter().find(|c| c["kind"] == "voice").unwrap();
    let voice = ChannelId(uuid(&voice["id"]));
    Setup { app, state, db, guild, voice, ana, bia, caio, eve }
}

impl Setup {
    /// Uma chamada em `/guilds/{id}/music{path}`, com corpo bruto.
    async fn raw(
        &self,
        u: &User,
        method: &str,
        path: &str,
        body: Vec<u8>,
    ) -> (StatusCode, Vec<u8>) {
        let kind = if path == "/player" { "application/json" } else { "application/octet-stream" };
        let req = Request::builder()
            .method(method)
            .uri(format!("/guilds/{}/music{path}", self.guild))
            .header(header::AUTHORIZATION, format!("Bearer {}", u.token))
            .header(header::CONTENT_TYPE, kind)
            .body(Body::from(body))
            .unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        (status, res.into_body().collect().await.unwrap().to_bytes().to_vec())
    }

    async fn add(&self, u: &User, title: &str, packets: u32) -> MusicTrack {
        let (status, body) = self.raw(u, "POST", &format!("?title={title}"), audio(packets)).await;
        assert_eq!(status, StatusCode::CREATED, "{}", String::from_utf8_lossy(&body));
        serde_json::from_slice(&body).unwrap()
    }

    async fn remove(&self, u: &User, track: TrackId) -> StatusCode {
        self.raw(u, "DELETE", &format!("/{track}"), vec![]).await.0
    }

    async fn library(&self) -> Vec<MusicTrack> {
        let (status, body) = self.raw(&self.bia, "GET", "", vec![]).await;
        assert_eq!(status, StatusCode::OK);
        serde_json::from_slice(&body).unwrap()
    }

    async fn command(&self, u: &User, command: &MusicCommand) -> StatusCode {
        self.raw(u, "POST", "/player", serde_json::to_vec(command).unwrap()).await.0
    }

    /// Um comando que dá certo.
    async fn ok(&self, u: &User, command: MusicCommand) {
        assert_eq!(self.command(u, &command).await, StatusCode::NO_CONTENT, "{command:?}");
    }

    fn enter(&self, u: &User) {
        self.state.voice_states.join(self.guild, self.voice, u.id, None);
    }

    fn player(&self) -> Option<MusicPlayer> {
        let rooms = self.state.players.guild(self.guild);
        assert!(rooms.iter().all(|room| room.channel_id == self.voice));
        rooms.into_iter().next().and_then(|room| room.player)
    }

    /// Enche a biblioteca até `total` faixas, direto no banco.
    async fn fill(&self, total: usize) {
        sqlx::query(
            "INSERT INTO music_tracks (id, guild_id, title, packets, audio)
             SELECT gen_random_uuid(), $1, 'faixa ' || n, 50, '' FROM generate_series(1, $2) n",
        )
        .bind(self.guild.0)
        .bind(i32::try_from(total).unwrap())
        .execute(&self.db)
        .await
        .unwrap();
    }

    async fn set(&self, sql: &'static str, user: &User) {
        let set = sqlx::query(sql).bind(self.guild.0).bind(user.id.0);
        assert_eq!(set.execute(&self.db).await.unwrap().rows_affected(), 1);
    }

    async fn timeout(&self, user: &User) {
        let sql = "UPDATE guild_members SET timeout_until = now() + interval '1 hour'
                   WHERE guild_id = $1 AND user_id = $2";
        self.set(sql, user).await;
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn any_member_uploads_and_only_the_author_or_a_manager_deletes(db: PgPool) {
    let s = setup(db).await;
    let (status, body) =
        s.raw(&s.bia, "POST", "?title=%20Zanzibar%20&artist=Cor", audio(100)).await;
    assert_eq!(status, StatusCode::CREATED);
    let track: MusicTrack = serde_json::from_slice(&body).unwrap();
    let expected = MusicTrack {
        id: track.id,
        title: "Zanzibar".into(),
        artist: Some("Cor".into()),
        duration_ms: 2000,
        created_by: Some(s.bia.id),
    };
    assert_eq!(track, expected);
    let other = s.add(&s.ana, "aurora", 50).await;
    assert_eq!(other.artist, None);
    assert_eq!(
        s.library().await,
        [other.clone(), expected],
        "alfabética, sem ligar para maiúsculas"
    );

    let promote =
        "UPDATE guild_members SET role = 'moderator' WHERE guild_id = $1 AND user_id = $2";
    for step in ["membro", "moderador sem o interruptor"] {
        assert_eq!(s.remove(&s.caio, track.id).await, StatusCode::FORBIDDEN, "{step}");
        s.set(promote, &s.caio).await;
    }
    let on = Some(json!({"manage_sounds": true}));
    let uri = format!("/guilds/{}/moderation", s.guild);
    common::call(&s.app, "PATCH", &uri, on, Some(&s.ana.token), None).await;
    assert_eq!(s.remove(&s.caio, track.id).await, StatusCode::NO_CONTENT);
    assert_eq!(s.remove(&s.caio, track.id).await, StatusCode::NOT_FOUND);
    let own = s.add(&s.bia, "minha", 50).await;
    s.timeout(&s.bia).await;
    assert_eq!(s.remove(&s.bia, own.id).await, StatusCode::FORBIDDEN, "de timeout");
    let upload = s.raw(&s.bia, "POST", "?title=x", audio(50)).await.0;
    assert_eq!(upload, StatusCode::FORBIDDEN, "de timeout");
    assert_eq!(s.remove(&s.ana, own.id).await, StatusCode::NO_CONTENT, "a dona, sempre");

    let log: Vec<(String, Uuid, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT action, actor_id, target_id, detail FROM moderation_log
         WHERE action LIKE 'music%' ORDER BY id",
    )
    .fetch_all(&s.db)
    .await
    .unwrap();
    let (ana, bia, caio) = (s.ana.id.0, s.bia.id.0, s.caio.id.0);
    assert_eq!(
        log,
        [
            ("music_add".into(), bia, None, "Zanzibar".into()),
            ("music_add".into(), ana, None, "aurora".into()),
            ("music_remove".into(), caio, Some(bia), "Zanzibar".into()),
            ("music_add".into(), bia, None, "minha".into()),
            ("music_remove".into(), ana, Some(bia), "minha".into()),
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn bad_uploads_are_refused_and_nothing_is_stored(db: PgPool) {
    let s = setup(db).await;
    let long = format!("?title={}", "a".repeat(81));
    for (path, body, expected) in [
        ("?title=x", audio(MAX_PACKETS + 1), StatusCode::UNPROCESSABLE_ENTITY),
        ("?title=x", audio(49), StatusCode::UNPROCESSABLE_ENTITY),
        ("?title=x", vec![0; 50 * PACKET_BYTES], StatusCode::UNPROCESSABLE_ENTITY),
        ("?title=x", audio(60)[1..].to_vec(), StatusCode::UNPROCESSABLE_ENTITY),
        ("?title=", audio(60), StatusCode::UNPROCESSABLE_ENTITY),
        ("?title=x&artist=a%0Ab", audio(60), StatusCode::UNPROCESSABLE_ENTITY),
        (long.as_str(), audio(60), StatusCode::UNPROCESSABLE_ENTITY),
        ("", audio(60), StatusCode::BAD_REQUEST),
    ] {
        let len = body.len();
        assert_eq!(s.raw(&s.ana, "POST", path, body).await.0, expected, "{path}, {len} bytes");
    }
    assert!(s.library().await.is_empty());
    assert_eq!(s.add(&s.ana, "maior", MAX_PACKETS).await.duration_ms, 600_000);
}

#[sqlx::test(migrations = "../migrations")]
async fn the_library_and_the_storage_have_a_ceiling(db: PgPool) {
    let mut s = setup(db).await;
    s.fill(MAX_TRACKS - 1).await;
    // O espaço de todos: as 99 faixas de mentira contam 1,58 MB, e sobram 0,41.
    s.state.caps.music_mb = 2;
    s.app = router(s.state.clone());
    let big = s.raw(&s.ana, "POST", "?title=x", audio(1301)).await.0;
    assert_eq!(big, StatusCode::CONFLICT, "não cabe no espaço");
    s.add(&s.ana, "cabe", 1300).await;
    s.state.caps.music_mb = 5000;
    s.app = router(s.state.clone());
    let full = s.raw(&s.ana, "POST", "?title=x", audio(50)).await.0;
    assert_eq!(full, StatusCode::CONFLICT, "a biblioteca encheu");
    assert_eq!(s.library().await.len(), MAX_TRACKS);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_track_comes_in_chunks_from_any_point(db: PgPool) {
    let s = setup(db).await;
    let track = s.add(&s.bia, "longa", 1000).await.id;
    let whole = audio(1000);
    let packets = CHUNK_PACKETS as usize;
    let chunk =
        async |query: &str| s.raw(&s.caio, "GET", &format!("/{track}{query}"), vec![]).await;
    assert_eq!(chunk("").await, (StatusCode::OK, whole[..packets * PACKET_BYTES].to_vec()));
    assert_eq!(chunk("?from=799").await.1, whole[799 * PACKET_BYTES..]);
    assert_eq!(chunk("?from=1000").await, (StatusCode::OK, vec![]));
    assert_eq!(chunk("?from=4294967295").await, (StatusCode::OK, vec![]));
}

#[sqlx::test(migrations = "../migrations")]
async fn outsiders_and_other_guilds_see_nothing(db: PgPool) {
    let mut s = setup(db).await;
    let track = s.add(&s.bia, "nossa", 50).await.id;
    let not_found = async |s: &Setup, u: &User| {
        let path = format!("/{track}");
        assert_eq!(s.raw(u, "GET", &path, vec![]).await.0, StatusCode::NOT_FOUND);
        assert_eq!(s.remove(u, track).await, StatusCode::NOT_FOUND);
    };
    not_found(&s, &s.eve).await;
    assert_eq!(s.raw(&s.eve, "GET", "", vec![]).await.0, StatusCode::NOT_FOUND);
    assert_eq!(s.raw(&s.eve, "POST", "?title=x", audio(50)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(s.command(&s.eve, &MusicCommand::Play).await, StatusCode::NOT_FOUND);

    // A faixa é de um servidor só: pelo caminho de outro, nem a dona dos dois a alcança.
    let mine = s.guild;
    let body = Some(json!({"name": "Outro"}));
    let other = common::call(&s.app, "POST", "/guilds", body, Some(&s.ana.token), None).await.body;
    s.guild = GuildId(uuid(&other["id"]));
    not_found(&s, &s.ana).await;
    let elsewhere = ChannelId(Uuid::from_u128(10));
    s.state.voice_states.join(s.guild, elsewhere, s.ana.id, None);
    let add = MusicCommand::Add { tracks: vec![track] };
    assert_eq!(s.command(&s.ana, &add).await, StatusCode::NOT_FOUND);

    // Apagar o canal leva o player; o servidor, também as faixas.
    s.guild = mine;
    s.enter(&s.ana);
    s.ok(&s.ana, add.clone()).await;
    assert!(s.player().is_some());
    let uri = format!("/channels/{}", s.voice);
    common::call(&s.app, "DELETE", &uri, None, Some(&s.ana.token), None).await;
    assert!(s.player().is_none());
    s.enter(&s.ana);
    s.ok(&s.ana, add).await;
    let uri = format!("/guilds/{mine}");
    common::call(&s.app, "DELETE", &uri, None, Some(&s.ana.token), None).await;
    assert!(s.player().is_none());
    let left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM music_tracks").fetch_one(&s.db).await.unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn whoever_is_in_the_room_controls_the_player(db: PgPool) {
    let s = setup(db).await;
    let mut tracks = Vec::new();
    for title in ["a", "b", "c"] {
        tracks.push(s.add(&s.bia, title, 500).await.id);
    }
    let add = |n: &[usize]| MusicCommand::Add { tracks: n.iter().map(|n| tracks[*n]).collect() };

    // Fora da voz, e de timeout, ninguém manda.
    assert_eq!(s.command(&s.ana, &add(&[0])).await, StatusCode::FORBIDDEN);
    s.enter(&s.caio);
    s.timeout(&s.caio).await;
    assert_eq!(s.command(&s.caio, &add(&[0])).await, StatusCode::FORBIDDEN);
    s.enter(&s.ana);
    s.ok(&s.ana, MusicCommand::Play).await;
    assert_eq!(s.player(), None, "sem fila, tocar não faz nada");

    s.ok(&s.ana, add(&[2, 0, 1])).await;
    s.enter(&s.bia);
    s.ok(&s.bia, add(&[0])).await;
    let now = s.player().unwrap();
    let items: Vec<_> = now.items.iter().map(|i| (i.track_id, i.user_id, i.duration_ms)).collect();
    let (ana, bia) = (s.ana.id, s.bia.id);
    assert_eq!(
        items,
        [2, 0, 1, 0]
            .map(|n| tracks[n])
            .into_iter()
            .zip([ana, ana, ana, bia])
            .map(|(track, user)| (track, user, 10_000))
            .collect::<Vec<_>>(),
        "na ordem do pedido"
    );
    let ids: Vec<u32> = now.items.iter().map(|i| i.id).collect();
    assert_eq!((now.current, now.playing), (ids[0], true));

    // Cada comando chega à função dele. As regras de cada um estão nos testes do `music.rs`.
    s.ok(&s.bia, MusicCommand::Next { item: ids[0] }).await;
    assert_eq!(s.player().unwrap().current, ids[1]);
    s.ok(&s.ana, MusicCommand::Previous { item: ids[1] }).await;
    assert_eq!(s.player().unwrap().current, ids[0]);
    s.ok(&s.ana, MusicCommand::Jump { item: ids[2] }).await;
    s.ok(&s.ana, MusicCommand::Pause).await;
    s.ok(&s.ana, MusicCommand::Seek { position_ms: 7000 }).await;
    s.ok(&s.ana, MusicCommand::Repeat { on: true }).await;
    s.ok(&s.ana, MusicCommand::Remove { item: ids[0] }).await;
    s.ok(&s.ana, MusicCommand::Shuffle).await;
    let now = s.player().unwrap();
    assert_eq!(
        (now.current, now.playing, now.position_ms, now.repeat, now.items.len()),
        (ids[2], false, 7000, true, 3)
    );
    s.ok(&s.ana, MusicCommand::Play).await;
    assert!(s.player().unwrap().playing);

    // A faixa apagada da biblioteca sai da fila.
    assert_eq!(s.remove(&s.bia, tracks[1]).await, StatusCode::NO_CONTENT);
    assert_eq!(s.player().unwrap().items.len(), 2);
    s.ok(&s.ana, MusicCommand::Stop).await;
    assert_eq!(s.player(), None);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_video_enters_the_queue_and_gets_its_length(db: PgPool) {
    let s = setup(db).await;
    s.enter(&s.ana);
    let video = |id: &str, title: &str| MusicCommand::AddVideo {
        video: Video { id: id.into(), title: title.into() },
    };
    for bad in [video("aB3-_67890'", "Clipe"), video("curto", "Clipe"), video("aB3-_678901", " ")] {
        assert_eq!(s.command(&s.ana, &bad).await, StatusCode::UNPROCESSABLE_ENTITY, "{bad:?}");
    }
    assert!(s.player().is_none());

    s.ok(&s.ana, video("aB3-_678901", " Clipe ")).await;
    let item = s.player().unwrap().items.remove(0);
    assert_eq!(item.video, Some(Video { id: "aB3-_678901".into(), title: "Clipe".into() }));
    s.ok(&s.ana, MusicCommand::VideoLength { item: item.id, duration_ms: 200_000 }).await;
    assert_eq!(s.player().unwrap().items[0].duration_ms, 200_000);

    let track = s.add(&s.bia, "a", 50).await.id;
    s.ok(&s.ana, MusicCommand::Add { tracks: vec![track; 99] }).await;
    let full = s.command(&s.ana, &video("aB3-_678901", "Clipe")).await;
    assert_eq!(full, StatusCode::CONFLICT);
}

#[sqlx::test(migrations = "../migrations")]
async fn a_full_queue_and_too_many_commands_are_refused(db: PgPool) {
    let s = setup(db).await;
    let track = s.add(&s.bia, "a", 50).await.id;
    s.enter(&s.ana);
    let add = MusicCommand::Add { tracks: vec![track; 200] };
    s.ok(&s.ana, add.clone()).await;
    assert_eq!(s.player().unwrap().items.len(), 100);
    assert_eq!(s.command(&s.ana, &add).await, StatusCode::CONFLICT);
    let mut refused = false;
    for _ in 0..40 {
        refused |= s.command(&s.ana, &MusicCommand::Play).await == StatusCode::TOO_MANY_REQUESTS;
    }
    assert!(refused);
}

#[sqlx::test(migrations = "../migrations")]
async fn the_apps_hear_about_every_change_and_the_queue_moves_alone(db: PgPool) {
    let s = setup(db).await;
    let (conn, mut queue) = s.state.hub.register(s.caio.id, None);
    s.state.hub.subscribe(conn, s.guild);
    let mut event = async || {
        let json = tokio::time::timeout(Duration::from_secs(10), queue.recv()).await;
        serde_json::from_str::<ServerEvent>(&json.expect("nenhum aviso").unwrap()).unwrap()
    };
    let library = ServerEvent::GuildMusicUpdate { guild_id: s.guild };
    let track = s.add(&s.bia, "a", 50).await.id;
    assert_eq!(event().await, library);

    music::spawn(s.state.clone());
    s.enter(&s.ana);
    s.ok(&s.ana, MusicCommand::Add { tracks: vec![track, track] }).await;
    // Duas faixas de 1 s: começa uma, começa a outra, e acaba.
    let mut seen = Vec::new();
    for _ in 0..3 {
        let ServerEvent::MusicUpdate { guild_id, room: RoomMusic { channel_id, player } } =
            event().await
        else {
            panic!("esperava MUSIC_UPDATE");
        };
        assert_eq!((guild_id, channel_id), (s.guild, s.voice));
        seen.push(player.map(|p| p.current));
    }
    assert_eq!(seen, [Some(1), Some(2), None]);

    // Um comando que não muda nada não avisa ninguém: o próximo aviso já é o de apagar.
    s.ok(&s.ana, MusicCommand::Pause).await;
    assert_eq!(s.remove(&s.bia, track).await, StatusCode::NO_CONTENT);
    assert_eq!(event().await, library);
}
