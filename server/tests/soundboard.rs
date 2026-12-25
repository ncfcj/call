//! Testes de integração do quadro de áudios: quem adiciona, muda, baixa e toca os sons do servidor.

mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use call_server::{state::AppState, voice_state::VoiceFlags};
use common::{invite_path, register, router, state};
use http_body_util::BodyExt;
use proto::{ChannelId, GuildId, SoundId, UserId, soundboard::MAX_SOUNDS};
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

/// `secs` segundos de um tom alto em 24 kHz.
fn tone(secs: f32) -> Vec<u8> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (secs * 24_000.0) as usize;
    (0..n).flat_map(|i| (if i % 20 < 10 { 20_000_i16 } else { -20_000 }).to_le_bytes()).collect()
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
    /// Uma chamada em `/guilds/{id}/sounds{path}`, com corpo bruto.
    async fn raw(
        &self,
        u: &User,
        method: &str,
        path: &str,
        body: Vec<u8>,
    ) -> (StatusCode, Vec<u8>) {
        let kind = if method == "PATCH" { "application/json" } else { "application/octet-stream" };
        let req = Request::builder()
            .method(method)
            .uri(format!("/guilds/{}/sounds{path}", self.guild))
            .header(header::AUTHORIZATION, format!("Bearer {}", u.token))
            .header(header::CONTENT_TYPE, kind)
            .body(Body::from(body))
            .unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        (status, res.into_body().collect().await.unwrap().to_bytes().to_vec())
    }

    async fn status(&self, u: &User, method: &str, path: &str) -> StatusCode {
        self.raw(u, method, path, vec![]).await.0
    }

    async fn add(&self, u: &User, name: &str) -> String {
        let (status, body) = self.raw(u, "POST", &format!("?name={name}"), tone(0.1)).await;
        assert_eq!(status, StatusCode::CREATED, "{}", String::from_utf8_lossy(&body));
        let sound: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(sound["created_by"], json!(u.id));
        format!("/{}", sound["id"].as_str().unwrap())
    }

    async fn rename(&self, u: &User, sound: &str, name: &str) -> StatusCode {
        self.raw(u, "PATCH", sound, json!({"name": name}).to_string().into_bytes()).await.0
    }

    async fn play(&self, u: &User, sound: &str) -> StatusCode {
        self.status(u, "POST", &format!("{sound}/play")).await
    }

    async fn names(&self) -> Vec<String> {
        let (status, body) = self.raw(&self.bia, "GET", "", vec![]).await;
        assert_eq!(status, StatusCode::OK);
        let list: Vec<proto::GuildSound> = serde_json::from_slice(&body).unwrap();
        list.into_iter().map(|s| s.name).collect()
    }

    /// Enche o quadro até `total` sons, direto no banco (o envio tem limite por hora).
    async fn fill(&self, total: usize) {
        sqlx::query(
            "INSERT INTO guild_sounds (id, guild_id, name, pcm)
             SELECT gen_random_uuid(), $1, 'som ' || n, '' FROM generate_series(1, $2) n",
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
async fn any_member_adds_and_only_the_author_or_a_manager_changes(db: PgPool) {
    let s = setup(db).await;
    let sound = s.add(&s.bia, "%20buzina%20").await;
    s.add(&s.ana, "Aplausos").await;
    assert_eq!(s.names().await, ["Aplausos", "buzina"], "alfabética, sem os espaços das pontas");

    // Outro membro e um moderador sem o interruptor não mexem no som da bia; ela mexe.
    let promote =
        "UPDATE guild_members SET role = 'moderator' WHERE guild_id = $1 AND user_id = $2";
    for step in ["membro", "moderador sem o interruptor"] {
        assert_eq!(s.rename(&s.caio, &sound, "x").await, StatusCode::FORBIDDEN, "{step}");
        assert_eq!(s.status(&s.caio, "DELETE", &sound).await, StatusCode::FORBIDDEN, "{step}");
        s.set(promote, &s.caio).await;
    }
    assert_eq!(s.rename(&s.bia, &sound, " Corneta ").await, StatusCode::OK);
    assert_eq!(s.rename(&s.bia, &sound, " ").await, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(s.names().await, ["Aplausos", "Corneta"]);

    // Com o interruptor, o moderador mexe; a dona, sempre.
    let on = Some(json!({"manage_sounds": true}));
    let uri = format!("/guilds/{}/moderation", s.guild);
    let guild = common::call(&s.app, "PATCH", &uri, on, Some(&s.ana.token), None).await.body;
    assert_eq!(guild["moderation"]["manage_sounds"], true);
    assert_eq!(s.rename(&s.caio, &sound, "Sino").await, StatusCode::OK);
    assert_eq!(s.rename(&s.ana, &sound, "Gongo").await, StatusCode::OK);
    assert_eq!(s.status(&s.caio, "DELETE", &sound).await, StatusCode::NO_CONTENT);
    assert_eq!(s.names().await, ["Aplausos"]);

    // Quem adicionou e quem apagou ficam no registro.
    let log: Vec<(String, Uuid, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT action, actor_id, target_id, detail FROM moderation_log
         WHERE action LIKE 'sound%' ORDER BY id",
    )
    .fetch_all(&s.db)
    .await
    .unwrap();
    let (ana, bia, caio) = (s.ana.id.0, s.bia.id.0, s.caio.id.0);
    assert_eq!(
        log,
        [
            ("sound_add".into(), bia, None, "buzina".into()),
            ("sound_add".into(), ana, None, "Aplausos".into()),
            ("sound_remove".into(), caio, Some(bia), "Gongo".into()),
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn bad_uploads_are_refused_and_nothing_is_stored(db: PgPool) {
    let s = setup(db).await;
    let long_name = format!("?name={}", "a".repeat(33));
    for (path, body, expected) in [
        ("?name=x", tone(5.001), StatusCode::PAYLOAD_TOO_LARGE),
        ("?name=x", tone(0.04), StatusCode::UNPROCESSABLE_ENTITY),
        ("?name=x", vec![0; 4800], StatusCode::UNPROCESSABLE_ENTITY),
        ("?name=x", tone(1.0)[1..].to_vec(), StatusCode::UNPROCESSABLE_ENTITY),
        ("?name=", tone(1.0), StatusCode::UNPROCESSABLE_ENTITY),
        ("?name=a%0Ab", tone(1.0), StatusCode::UNPROCESSABLE_ENTITY),
        (long_name.as_str(), tone(1.0), StatusCode::UNPROCESSABLE_ENTITY),
        ("", tone(1.0), StatusCode::BAD_REQUEST),
    ] {
        let len = body.len();
        assert_eq!(s.raw(&s.ana, "POST", path, body).await.0, expected, "{path}, {len} bytes");
    }
    assert!(s.names().await.is_empty());
    // O maior aceito.
    assert_eq!(s.raw(&s.ana, "POST", "?name=x", tone(5.0)).await.0, StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn the_board_never_passes_the_limit(db: PgPool) {
    let s = setup(db).await;
    s.fill(MAX_SOUNDS - 1).await;
    // Outro envio está no meio, com o servidor travado e a última vaga ainda não confirmada.
    let mut other = s.db.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM guilds WHERE id = $1 FOR UPDATE")
        .bind(s.guild.0)
        .execute(&mut *other)
        .await
        .unwrap();
    sqlx::query("INSERT INTO guild_sounds (id, guild_id, name, pcm) VALUES ($1, $2, 'último', '')")
        .bind(Uuid::from_u128(1))
        .bind(s.guild.0)
        .execute(&mut *other)
        .await
        .unwrap();
    // Este só continua quando o outro confirma, e aí já não há vaga.
    let confirm = async {
        let waiting = "SELECT EXISTS (SELECT 1 FROM pg_stat_activity
                       WHERE datname = current_database() AND wait_event_type = 'Lock')";
        while !sqlx::query_scalar::<_, bool>(waiting).fetch_one(&s.db).await.unwrap() {
            tokio::task::yield_now().await;
        }
        other.commit().await.unwrap();
    };
    let ((status, _), ()) = tokio::join!(s.raw(&s.ana, "POST", "?name=a", tone(0.1)), confirm);
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(s.names().await.len(), MAX_SOUNDS);
}

#[sqlx::test(migrations = "../migrations")]
async fn each_person_adds_ten_sounds_per_hour(db: PgPool) {
    let s = setup(db).await;
    for n in 0..10 {
        s.add(&s.bia, &format!("s{n}")).await;
    }
    let again = s.raw(&s.bia, "POST", "?name=x", tone(0.1)).await.0;
    assert_eq!(again, StatusCode::TOO_MANY_REQUESTS);
    s.add(&s.caio, "outro").await;
}

#[sqlx::test(migrations = "../migrations")]
async fn outsiders_and_other_guilds_see_nothing(db: PgPool) {
    let mut s = setup(db).await;
    let sound = s.add(&s.bia, "buzina").await;
    let (status, pcm) = s.raw(&s.caio, "GET", &sound, vec![]).await;
    assert_eq!((status, pcm.len()), (StatusCode::OK, 4800));

    let not_found = async |s: &Setup, u: &User| {
        assert_eq!(s.status(u, "GET", &sound).await, StatusCode::NOT_FOUND);
        assert_eq!(s.status(u, "DELETE", &sound).await, StatusCode::NOT_FOUND);
        assert_eq!(s.rename(u, &sound, "x").await, StatusCode::NOT_FOUND);
        assert_eq!(s.play(u, &sound).await, StatusCode::NOT_FOUND);
    };
    not_found(&s, &s.eve).await;
    assert_eq!(s.status(&s.eve, "GET", "").await, StatusCode::NOT_FOUND);
    let add = s.raw(&s.eve, "POST", "?name=x", tone(0.1)).await.0;
    assert_eq!(add, StatusCode::NOT_FOUND);

    // O som é de um servidor só: pelo caminho de outro, nem a dona dos dois o alcança.
    let mine = s.guild;
    let body = Some(json!({"name": "Outro"}));
    let other = common::call(&s.app, "POST", "/guilds", body, Some(&s.ana.token), None).await.body;
    s.guild = GuildId(uuid(&other["id"]));
    not_found(&s, &s.ana).await;

    // Apagar o servidor leva os sons.
    let uri = format!("/guilds/{mine}");
    common::call(&s.app, "DELETE", &uri, None, Some(&s.ana.token), None).await;
    let left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM guild_sounds").fetch_one(&s.db).await.unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrations = "../migrations")]
async fn playing_tells_the_guild_who_where_and_what(db: PgPool) {
    let s = setup(db).await;
    let sound = s.add(&s.bia, "buzina").await;
    let (conn, mut queue) = s.state.hub.register(s.caio.id, None);
    s.state.hub.subscribe(conn, s.guild);
    let mut events = || {
        let mut all = Vec::new();
        while let Ok(json) = queue.try_recv() {
            all.push(serde_json::from_str::<Value>(&json).unwrap());
        }
        all
    };

    // Fora da voz, e na voz de outro servidor.
    assert_eq!(s.play(&s.ana, &sound).await, StatusCode::FORBIDDEN);
    let elsewhere = (GuildId(Uuid::from_u128(9)), ChannelId(Uuid::from_u128(10)));
    s.state.voice_states.join(elsewhere.0, elsewhere.1, s.ana.id, None);
    assert_eq!(s.play(&s.ana, &sound).await, StatusCode::FORBIDDEN);

    // Sem som, não; mudo, sim. A recusa não gasta a vez.
    s.state.voice_states.join(s.guild, s.voice, s.ana.id, None);
    let deaf = VoiceFlags { muted: true, deafened: true, ..VoiceFlags::default() };
    s.state.voice_states.set_flags(s.ana.id, deaf);
    assert_eq!(s.play(&s.ana, &sound).await, StatusCode::FORBIDDEN);
    assert!(events().is_empty(), "nenhuma recusa avisa ninguém");
    s.state.voice_states.set_flags(s.ana.id, VoiceFlags { deafened: false, ..deaf });
    assert_eq!(s.play(&s.ana, &sound).await, StatusCode::NO_CONTENT);
    let id = SoundId(sound[1..].parse().unwrap());
    assert_eq!(
        events(),
        [json!({"t": "SOUND_PLAY", "d": {
            "guild_id": s.guild, "channel_id": s.voice, "sound_id": id, "user_id": s.ana.id,
        }})]
    );

    // De novo em seguida, a mesma pessoa espera; outra, não.
    assert_eq!(s.play(&s.ana, &sound).await, StatusCode::TOO_MANY_REQUESTS);
    s.state.voice_states.join(s.guild, s.voice, s.bia.id, None);
    assert_eq!(s.play(&s.bia, &sound).await, StatusCode::NO_CONTENT);
    events();

    // Cada mudança no quadro avisa para pedir a lista de novo.
    s.add(&s.bia, "sino").await;
    s.rename(&s.bia, &sound, "corneta").await;
    s.status(&s.bia, "DELETE", &sound).await;
    let update = json!({"t": "GUILD_SOUNDS_UPDATE", "d": {"guild_id": s.guild}});
    assert_eq!(events(), [update.clone(), update.clone(), update]);
}

#[sqlx::test(migrations = "../migrations")]
async fn timeout_blocks_adding_changing_and_playing(db: PgPool) {
    let s = setup(db).await;
    let sound = s.add(&s.bia, "buzina").await;
    s.state.voice_states.join(s.guild, s.voice, s.bia.id, None);
    s.timeout(&s.bia).await;
    let add = s.raw(&s.bia, "POST", "?name=x", tone(0.1)).await.0;
    assert_eq!(add, StatusCode::FORBIDDEN);
    assert_eq!(s.rename(&s.bia, &sound, "x").await, StatusCode::FORBIDDEN);
    assert_eq!(s.status(&s.bia, "DELETE", &sound).await, StatusCode::FORBIDDEN);
    assert_eq!(s.play(&s.bia, &sound).await, StatusCode::FORBIDDEN);
    assert_eq!(s.names().await, ["buzina"], "ainda vê o quadro");
}
