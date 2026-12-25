//! Testes de integração de servidores, canais, convites e histórico de mensagens.

mod common;

use axum::{Router, http::StatusCode};
use common::{Reply, app, call, invite_path, register};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Cadastra um usuário e devolve o access token.
async fn user(app: &Router, username: &str) -> String {
    let r = register(app, username).await;
    assert_eq!(r.status, StatusCode::CREATED);
    r.body["access_token"].as_str().unwrap().to_owned()
}

async fn get(app: &Router, token: &str, uri: &str) -> Reply {
    call(app, "GET", uri, None, Some(token), None).await
}

async fn send(app: &Router, token: &str, method: &str, uri: &str, body: Option<Value>) -> Reply {
    call(app, method, uri, body, Some(token), None).await
}

/// Cria um servidor e devolve o corpo da resposta.
async fn create_guild(app: &Router, token: &str, name: &str) -> Value {
    let r = send(app, token, "POST", "/guilds", Some(json!({"name": name}))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    r.body
}

fn id(v: &Value) -> &str {
    v["id"].as_str().unwrap()
}

/// O primeiro canal de texto do servidor (o `geral` padrão).
async fn text_channel(app: &Router, token: &str, guild: &Value) -> String {
    let r = get(app, token, &format!("/guilds/{}/channels", id(guild))).await;
    let channels = r.body.as_array().unwrap();
    let text = channels.iter().find(|c| c["kind"] == "text").unwrap();
    id(text).to_owned()
}

#[sqlx::test(migrations = "../migrations")]
async fn new_guild_has_owner_and_default_channels(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let guild = create_guild(&app, &ana, "  Amigos ").await;
    assert_eq!(guild["name"], "Amigos");
    assert_eq!(guild["invite_code"], "", "o código fixo foi aposentado; o campo fica vazio");

    let mine = get(&app, &ana, "/users/@me/guilds").await;
    assert_eq!(mine.status, StatusCode::OK);
    assert_eq!(mine.body, json!([guild]));

    let channels = get(&app, &ana, &format!("/guilds/{}/channels", id(&guild))).await.body;
    let summary: Vec<_> = channels
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["name"].clone(), c["kind"].clone()))
        .collect();
    assert_eq!(summary, [(json!("geral"), json!("text")), (json!("Geral"), json!("voice"))]);

    let members = get(&app, &ana, &format!("/guilds/{}/members", id(&guild))).await.body;
    assert_eq!(members.as_array().unwrap().len(), 1);
    assert_eq!(members[0]["user"]["username"], "ana");
    assert_eq!(members[0]["is_owner"], true);
}

#[sqlx::test(migrations = "../migrations")]
async fn invalid_guild_name_is_rejected(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    for name in ["   ", &"a".repeat(101)] {
        let r = send(&app, &ana, "POST", "/guilds", Some(json!({"name": name}))).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(r.body["code"], "validation");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn generated_invite_joins_the_guild(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let bia = user(&app, "bia").await;
    let guild = create_guild(&app, &ana, "Amigos").await;
    let invite = invite_path(&app, &ana, &guild).await;

    let r = send(&app, &bia, "POST", &invite, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body, guild);
    // Entrar de novo não duplica nem dá erro.
    assert_eq!(send(&app, &bia, "POST", &invite, None).await.status, StatusCode::OK);

    assert_eq!(get(&app, &bia, "/users/@me/guilds").await.body, json!([guild]));
    let members = get(&app, &bia, &format!("/guilds/{}/members", id(&guild))).await.body;
    let names: Vec<_> =
        members.as_array().unwrap().iter().map(|m| &m["user"]["username"]).collect();
    assert_eq!(names, [&json!("ana"), &json!("bia")]);

    let r = send(&app, &bia, "POST", "/invites/naoexiste", None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn outsider_cannot_see_the_guild(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let eve = user(&app, "eve").await;
    let guild = create_guild(&app, &ana, "Amigos").await;
    let channel = text_channel(&app, &ana, &guild).await;
    let g = id(&guild);

    assert_eq!(get(&app, &eve, "/users/@me/guilds").await.body, json!([]));
    for uri in [
        format!("/guilds/{g}"),
        format!("/guilds/{g}/channels"),
        format!("/guilds/{g}/members"),
        format!("/channels/{channel}/messages"),
    ] {
        let r = get(&app, &eve, &uri).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{uri}");
        assert_eq!(r.body["code"], "not_found");
    }
    let r = send(
        &app,
        &eve,
        "POST",
        &format!("/channels/{channel}/messages"),
        Some(json!({"content": "oi"})),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = send(&app, &eve, "DELETE", &format!("/guilds/{g}"), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn only_the_owner_manages_guild_and_channels(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let bia = user(&app, "bia").await;
    let guild = create_guild(&app, &ana, "Amigos").await;
    let g = id(&guild).to_owned();
    send(&app, &bia, "POST", &invite_path(&app, &ana, &guild).await, None).await;
    let channel = text_channel(&app, &ana, &guild).await;

    let rename = Some(json!({"name": "Novo nome"}));
    let new_channel = Some(json!({"name": "jogos", "kind": "voice"}));
    let attempts = [
        ("PATCH", format!("/guilds/{g}"), rename.clone()),
        ("DELETE", format!("/guilds/{g}"), None),
        ("POST", format!("/guilds/{g}/channels"), new_channel.clone()),
        ("PATCH", format!("/channels/{channel}"), rename.clone()),
        ("DELETE", format!("/channels/{channel}"), None),
    ];
    for (method, uri, body) in attempts {
        let r = send(&app, &bia, method, &uri, body).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{method} {uri}");
        assert_eq!(r.body["code"], "forbidden");
    }

    let r = send(&app, &ana, "PATCH", &format!("/guilds/{g}"), rename.clone()).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["name"], "Novo nome");

    let r = send(&app, &ana, "POST", &format!("/guilds/{g}/channels"), new_channel).await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.body["kind"], "voice");
    assert_eq!(r.body["position"], 2, "vai para o fim da lista");

    let r = send(&app, &ana, "PATCH", &format!("/channels/{channel}"), rename).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["name"], "Novo nome");

    let r = send(&app, &ana, "DELETE", &format!("/channels/{channel}"), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let channels = get(&app, &ana, &format!("/guilds/{g}/channels")).await.body;
    assert_eq!(channels.as_array().unwrap().len(), 2);

    let r = send(&app, &ana, "DELETE", &format!("/guilds/{g}"), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(get(&app, &ana, &format!("/guilds/{g}")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(get(&app, &bia, "/users/@me/guilds").await.body, json!([]));
}

#[sqlx::test(migrations = "../migrations")]
async fn members_leave_but_the_owner_does_not(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let bia = user(&app, "bia").await;
    let guild = create_guild(&app, &ana, "Amigos").await;
    let g = id(&guild);
    send(&app, &bia, "POST", &invite_path(&app, &ana, &guild).await, None).await;
    let leave = format!("/guilds/{g}/members/@me");

    let r = send(&app, &ana, "DELETE", &leave, None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    let r = send(&app, &bia, "DELETE", &leave, None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(get(&app, &bia, &format!("/guilds/{g}")).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn message_history_pages_in_both_directions(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let guild = create_guild(&app, &ana, "Amigos").await;
    let channel = text_channel(&app, &ana, &guild).await;
    let uri = format!("/channels/{channel}/messages");

    let mut ids = Vec::new();
    for n in 1..=5 {
        let r = send(&app, &ana, "POST", &uri, Some(json!({"content": format!("msg {n}")}))).await;
        assert_eq!(r.status, StatusCode::CREATED);
        assert_eq!(r.body["author"]["username"], "ana");
        ids.push(id(&r.body).to_owned());
    }
    let contents = |r: &Reply| -> Vec<String> {
        r.body
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["content"].as_str().unwrap().to_owned())
            .collect()
    };

    let all = get(&app, &ana, &uri).await;
    assert_eq!(contents(&all), ["msg 1", "msg 2", "msg 3", "msg 4", "msg 5"]);

    let latest = get(&app, &ana, &format!("{uri}?limit=2")).await;
    assert_eq!(contents(&latest), ["msg 4", "msg 5"]);

    let older = get(&app, &ana, &format!("{uri}?limit=2&before={}", ids[3])).await;
    assert_eq!(contents(&older), ["msg 2", "msg 3"]);

    let missed = get(&app, &ana, &format!("{uri}?limit=2&after={}", ids[1])).await;
    assert_eq!(contents(&missed), ["msg 3", "msg 4"]);

    let none = get(&app, &ana, &format!("{uri}?after={}", ids[4])).await;
    assert_eq!(none.body, json!([]));
}

#[sqlx::test(migrations = "../migrations")]
async fn invalid_message_requests_are_rejected(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let guild = create_guild(&app, &ana, "Amigos").await;
    let channel = text_channel(&app, &ana, &guild).await;
    let uri = format!("/channels/{channel}/messages");

    for content in ["   ", &"a".repeat(4001)] {
        let r = send(&app, &ana, "POST", &uri, Some(json!({"content": content}))).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let some_id = id(&guild);
    for query in ["limit=0", "limit=101", &format!("before={some_id}&after={some_id}")] {
        let r = get(&app, &ana, &format!("{uri}?{query}")).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn voice_channels_have_their_own_chat(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let guild = create_guild(&app, &ana, "Amigos").await;
    let channels = get(&app, &ana, &format!("/guilds/{}/channels", id(&guild))).await.body;
    let voice = channels.as_array().unwrap().iter().find(|c| c["kind"] == "voice").unwrap();
    let uri = format!("/channels/{}/messages", id(voice));

    let r = send(&app, &ana, "POST", &uri, Some(json!({"content": "olha a tela"}))).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let list = get(&app, &ana, &uri).await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.body[0]["content"], "olha a tela");
}

#[sqlx::test(migrations = "../migrations")]
async fn messages_outlive_their_author(db: PgPool) {
    let app = app(db.clone());
    let ana = user(&app, "ana").await;
    let bia = user(&app, "bia").await;
    let guild = create_guild(&app, &ana, "Amigos").await;
    send(&app, &bia, "POST", &invite_path(&app, &ana, &guild).await, None).await;
    let channel = text_channel(&app, &ana, &guild).await;
    let uri = format!("/channels/{channel}/messages");
    send(&app, &bia, "POST", &uri, Some(json!({"content": "tchau"}))).await;

    sqlx::query("DELETE FROM users WHERE username = 'bia'").execute(&db).await.unwrap();
    let r = get(&app, &ana, &uri).await;
    assert_eq!(r.body[0]["content"], "tchau");
    assert_eq!(r.body[0]["author"], Value::Null);
}

// --- Governança: cargos e interruptores (issue 01) -----------------------------------------

/// Servidor da ana (dona) com a bia e o caio como membros. Devolve o servidor e o id de cada um.
async fn guild_with_members(app: &Router) -> (Value, [String; 3], [String; 3]) {
    let mut tokens = Vec::new();
    let mut ids = Vec::new();
    for name in ["ana", "bia", "caio"] {
        let r = register(app, name).await;
        assert_eq!(r.status, StatusCode::CREATED);
        tokens.push(r.body["access_token"].as_str().unwrap().to_owned());
        ids.push(r.body["user"]["id"].as_str().unwrap().to_owned());
    }
    let guild = create_guild(app, &tokens[0], "Amigos").await;
    let invite = invite_path(app, &tokens[0], &guild).await;
    for token in &tokens[1..] {
        assert_eq!(send(app, token, "POST", &invite, None).await.status, StatusCode::OK);
    }
    (guild, tokens.try_into().unwrap(), ids.try_into().unwrap())
}

async fn role_of(app: &Router, token: &str, guild: &Value, user: &str) -> Value {
    let members = get(app, token, &format!("/guilds/{}/members", id(guild))).await.body;
    let member = members.as_array().unwrap().iter().find(|m| m["user"]["id"] == user).unwrap();
    member["role"].clone()
}

#[sqlx::test(migrations = "../migrations")]
async fn new_members_are_plain_members_and_switches_start_off(db: PgPool) {
    let app = app(db);
    let (guild, [ana, ..], [ana_id, bia_id, _]) = guild_with_members(&app).await;
    assert_eq!(
        guild["moderation"],
        json!({"kick": false, "timeout": false, "remove_from_voice": false, "restrict_channels": false, "manage_sounds": false})
    );
    assert_eq!(role_of(&app, &ana, &guild, &bia_id).await, "member");
    assert_eq!(role_of(&app, &ana, &guild, &ana_id).await, "member", "o dono é o owner_id");
    let members = get(&app, &ana, &format!("/guilds/{}/members", id(&guild))).await.body;
    assert!(members.as_array().unwrap().iter().all(|m| m["timeout_until"].is_null()));
}

#[sqlx::test(migrations = "../migrations")]
async fn only_the_owner_appoints_and_removes_moderators(db: PgPool) {
    let app = app(db.clone());
    let (guild, [ana, bia, caio], [ana_id, bia_id, caio_id]) = guild_with_members(&app).await;
    let role = |user: &str| format!("/guilds/{}/members/{user}/role", id(&guild));
    let moderator = Some(json!({"role": "moderator"}));

    let r = send(&app, &ana, "PUT", &role(&bia_id), moderator.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["role"], "moderator");
    assert_eq!(r.body["user"]["id"], bia_id.as_str());
    assert_eq!(role_of(&app, &caio, &guild, &bia_id).await, "moderator");

    // Moderador não promove ninguém, nem a si mesmo; membro também não.
    for (token, target) in [(&bia, &caio_id), (&bia, &bia_id), (&caio, &caio_id)] {
        let r = send(&app, token, "PUT", &role(target), moderator.clone()).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    }
    // O dono não tem cargo, nem pelas mãos dele.
    let r = send(&app, &ana, "PUT", &role(&ana_id), moderator.clone()).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // Quem não é membro não existe para a rota.
    let eve = user(&app, "eve").await;
    let eve_id = get(&app, &eve, "/users/@me").await.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        send(&app, &ana, "PUT", &role(&eve_id), moderator.clone()).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(&app, &eve, "PUT", &role(&bia_id), moderator.clone()).await.status,
        StatusCode::NOT_FOUND
    );
    // Cargo fora da lista.
    let r = send(&app, &ana, "PUT", &role(&caio_id), Some(json!({"role": "owner"}))).await;
    assert!(r.status.is_client_error(), "{}", r.status);

    // Destituir volta a membro, e a troca fica no registro de moderação.
    let r = send(&app, &ana, "PUT", &role(&bia_id), Some(json!({"role": "member"}))).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(role_of(&app, &ana, &guild, &bia_id).await, "member");
    let log: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT action, detail FROM moderation_log WHERE guild_id = $1::uuid ORDER BY id",
    )
    .bind(id(&guild))
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        log,
        [
            ("role".to_owned(), Some("moderator".to_owned())),
            ("role".to_owned(), Some("member".to_owned()))
        ]
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn only_the_owner_changes_the_moderator_switches(db: PgPool) {
    let app = app(db);
    let (guild, [ana, bia, _], [_, bia_id, _]) = guild_with_members(&app).await;
    let uri = format!("/guilds/{}/moderation", id(&guild));
    let promote = format!("/guilds/{}/members/{bia_id}/role", id(&guild));
    send(&app, &ana, "PUT", &promote, Some(json!({"role": "moderator"}))).await;

    let r = send(&app, &bia, "PATCH", &uri, Some(json!({"kick": true}))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "moderador não muda os interruptores");

    let r = send(&app, &ana, "PATCH", &uri, Some(json!({"kick": true, "restrict_channels": true})))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let on = json!({"kick": true, "timeout": false, "remove_from_voice": false, "restrict_channels": true, "manage_sounds": false});
    assert_eq!(r.body["moderation"], on);
    // Só o que veio no corpo muda.
    let r = send(&app, &ana, "PATCH", &uri, Some(json!({"timeout": true}))).await;
    assert_eq!(r.body["moderation"]["kick"], true);
    assert_eq!(r.body["moderation"]["timeout"], true);
    // Todos os membros veem os interruptores no servidor.
    let seen = get(&app, &bia, &format!("/guilds/{}", id(&guild))).await.body;
    assert_eq!(seen["moderation"]["timeout"], true);
}

// --- Governança: expulsar (issue 02) ---------------------------------------------------------

#[sqlx::test(migrations = "../migrations")]
async fn kick_follows_the_permission_matrix(db: PgPool) {
    let app = app(db.clone());
    let (guild, [ana, bia, caio], [ana_id, bia_id, caio_id]) = guild_with_members(&app).await;
    let g = id(&guild).to_owned();
    let kick = |user: &str| format!("/guilds/{g}/members/{user}");
    let role = |user: &str| format!("/guilds/{g}/members/{user}/role");
    let moderator = Some(json!({"role": "moderator"}));

    // Membro comum não expulsa; moderador sem o interruptor também não.
    assert_eq!(
        send(&app, &bia, "DELETE", &kick(&caio_id), None).await.status,
        StatusCode::FORBIDDEN
    );
    send(&app, &ana, "PUT", &role(&bia_id), moderator.clone()).await;
    assert_eq!(
        send(&app, &bia, "DELETE", &kick(&caio_id), None).await.status,
        StatusCode::FORBIDDEN
    );

    // Com o interruptor: nunca o dono, nem a si mesmo, nem outro moderador.
    let uri = format!("/guilds/{g}/moderation");
    send(&app, &ana, "PATCH", &uri, Some(json!({"kick": true}))).await;
    for target in [&ana_id, &bia_id] {
        assert_eq!(
            send(&app, &bia, "DELETE", &kick(target), None).await.status,
            StatusCode::FORBIDDEN
        );
    }
    send(&app, &ana, "PUT", &role(&caio_id), moderator.clone()).await;
    assert_eq!(
        send(&app, &bia, "DELETE", &kick(&caio_id), None).await.status,
        StatusCode::FORBIDDEN
    );
    send(&app, &ana, "PUT", &role(&caio_id), Some(json!({"role": "member"}))).await;

    // Quem não é membro não existe para a rota.
    let eve = user(&app, "eve").await;
    let eve_id = get(&app, &eve, "/users/@me").await.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        send(&app, &ana, "DELETE", &kick(&eve_id), None).await.status,
        StatusCode::NOT_FOUND
    );

    // A moderadora expulsa o caio: ele some da lista e perde o acesso.
    assert_eq!(
        send(&app, &bia, "DELETE", &kick(&caio_id), None).await.status,
        StatusCode::NO_CONTENT
    );
    let members = get(&app, &ana, &format!("/guilds/{g}/members")).await.body;
    assert!(members.as_array().unwrap().iter().all(|m| m["user"]["id"] != caio_id.as_str()));
    let text = text_channel(&app, &ana, &guild).await;
    for uri in [
        format!("/guilds/{g}"),
        format!("/guilds/{g}/channels"),
        format!("/channels/{text}/messages"),
    ] {
        let status = get(&app, &caio, &uri).await.status;
        assert!(matches!(status, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND), "{uri}: {status}");
    }

    // O dono expulsa a moderadora; o convite traz os dois de volta como membros comuns.
    assert_eq!(
        send(&app, &ana, "DELETE", &kick(&bia_id), None).await.status,
        StatusCode::NO_CONTENT
    );
    let invite = invite_path(&app, &ana, &guild).await;
    for token in [&bia, &caio] {
        assert_eq!(send(&app, token, "POST", &invite, None).await.status, StatusCode::OK);
    }
    assert_eq!(role_of(&app, &ana, &guild, &bia_id).await, "member");
    assert_eq!(role_of(&app, &ana, &guild, &caio_id).await, "member");

    let kicks: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT a.username, t.username FROM moderation_log l
         JOIN users a ON a.id = l.actor_id LEFT JOIN users t ON t.id = l.target_id
         WHERE l.guild_id = $1::uuid AND l.action = 'kick' ORDER BY l.id",
    )
    .bind(&g)
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        kicks,
        [("bia".to_owned(), Some("caio".to_owned())), ("ana".to_owned(), Some("bia".to_owned()))]
    );
}
