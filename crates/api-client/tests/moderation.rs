//! As rotas de moderação do `ApiClient` contra uma API falsa local: cada método vai no verbo, no
//! caminho e com o corpo que o servidor espera. Só no alvo nativo (a API falsa usa axum e tokio).
#![cfg(not(target_arch = "wasm32"))]

use std::sync::{Arc, Mutex};

use api_client::ApiClient;
use axum::{
    Json, Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use proto::{
    ChannelId, ChannelRestriction, CreateInviteRequest, Guild, GuildId, InviteDuration, Member,
    Moderation, RestrictionTarget, Role, TimeoutDuration, UpdateModerationRequest, User, UserId,
};
use serde_json::{Value, json};
use uuid::Uuid;

/// Verbo, caminho e corpo de cada pedido.
type Seen = Arc<Mutex<Vec<(String, String, Value)>>>;

const GUILD: GuildId = GuildId(Uuid::from_u128(1));
const USER: UserId = UserId(Uuid::from_u128(2));
const CHANNEL: ChannelId = ChannelId(Uuid::from_u128(3));

fn member(role: Role) -> Member {
    let user = User { id: USER, username: "caio".into(), display_name: "Caio".into() };
    Member { user, is_owner: false, role, timeout_until: None }
}

async fn any(State(seen): State<Seen>, req: Request) -> Response {
    let (method, path) = (req.method().to_string(), req.uri().path().to_owned());
    let bytes = axum::body::to_bytes(req.into_body(), 1 << 16).await.unwrap();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    seen.lock().unwrap().push((method.clone(), path.clone(), body.clone()));
    if path.ends_with("/restrictions") {
        // O PUT devolve a lista que recebeu; o GET, uma lista com o cargo de membro.
        let list = if method == "PUT" {
            body
        } else {
            json!([{"target": {"role": "member"}, "deny_send": true, "deny_modify": false}])
        };
        return Json(list).into_response();
    }
    if path.ends_with("/moderation") || path.ends_with("/owner") {
        let guild = Guild {
            id: GUILD,
            name: "Amigos".into(),
            owner_id: UserId(Uuid::nil()),
            invite_code: "x".into(),
            moderation: Moderation { kick: true, ..Moderation::default() },
        };
        return Json(guild).into_response();
    }
    if path.ends_with("/invites") {
        let invite = json!({
            "code": "hCXDYXjN", "guild_id": GUILD, "expires_at": "2026-12-03T12:00:00Z",
            "max_uses": 5, "uses": 0,
        });
        return (StatusCode::CREATED, Json(invite)).into_response();
    }
    if path.ends_with("/role") {
        return Json(member(Role::Moderator)).into_response();
    }
    if path.ends_with("/timeout") {
        return Json(member(Role::Member)).into_response();
    }
    StatusCode::NO_CONTENT.into_response()
}

#[tokio::test]
async fn moderation_routes_send_the_right_requests() {
    let seen = Seen::default();
    let app = Router::new().fallback(any).with_state(seen.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app).into_future());
    let api = ApiClient::new(format!("http://{addr}"));

    api.kick(GUILD, USER).await.unwrap();
    assert_eq!(api.set_role(GUILD, USER, Role::Moderator).await.unwrap().role, Role::Moderator);
    api.set_timeout(GUILD, USER, TimeoutDuration::OneHour).await.unwrap();
    api.clear_timeout(GUILD, USER).await.unwrap();
    let req = UpdateModerationRequest { kick: Some(true), ..Default::default() };
    assert!(api.update_moderation(GUILD, &req).await.unwrap().moderation.kick);
    api.remove_from_voice(CHANNEL, USER).await.unwrap();
    assert_eq!(api.transfer_ownership(GUILD, USER).await.unwrap().id, GUILD);
    api.delete_guild(GUILD).await.unwrap();
    let req =
        CreateInviteRequest { expires_in: InviteDuration::OneHour, max_uses: Some(5), note: None };
    let invite = api.create_invite(GUILD, &req).await.unwrap();
    assert_eq!((invite.code.as_str(), invite.max_uses, invite.uses), ("hCXDYXjN", Some(5), 0));
    let got = api.restrictions(CHANNEL).await.unwrap();
    assert_eq!(got[0].target, RestrictionTarget::Role(Role::Member));
    assert!(got[0].deny_send && !got[0].deny_modify);
    let person = ChannelRestriction {
        target: RestrictionTarget::User(USER),
        deny_send: false,
        deny_modify: true,
    };
    assert_eq!(api.set_restrictions(CHANNEL, &[person]).await.unwrap(), [person]);

    let (g, u, c) = (GUILD, USER, CHANNEL);
    let expected = [
        ("DELETE", format!("/guilds/{g}/members/{u}"), Value::Null),
        ("PUT", format!("/guilds/{g}/members/{u}/role"), json!({"role": "moderator"})),
        ("PUT", format!("/guilds/{g}/members/{u}/timeout"), json!({"duration": "1h"})),
        ("DELETE", format!("/guilds/{g}/members/{u}/timeout"), Value::Null),
        ("PATCH", format!("/guilds/{g}/moderation"), json!({"kick": true})),
        ("DELETE", format!("/channels/{c}/voice/participants/{u}"), Value::Null),
        ("PUT", format!("/guilds/{g}/owner"), json!({"user_id": u})),
        ("DELETE", format!("/guilds/{g}"), Value::Null),
        ("POST", format!("/guilds/{g}/invites"), json!({"expires_in": "1h", "max_uses": 5})),
        ("GET", format!("/channels/{c}/restrictions"), Value::Null),
        (
            "PUT",
            format!("/channels/{c}/restrictions"),
            json!([{"target": {"user": u}, "deny_send": false, "deny_modify": true}]),
        ),
    ];
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), expected.len());
    for ((method, path, body), (m, p, b)) in seen.iter().zip(expected) {
        assert_eq!((method.as_str(), path, body), (m, &p, &b));
    }
}

#[tokio::test]
async fn refused_moderation_is_an_error() {
    let app = Router::new().fallback(|| async {
        (StatusCode::FORBIDDEN, Json(json!({"code": "forbidden", "message": "não pode"})))
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app).into_future());
    let api = ApiClient::new(format!("http://{addr}"));
    assert_eq!(api.kick(GUILD, USER).await.unwrap_err().to_string(), "não pode");
    assert!(api.remove_from_voice(CHANNEL, USER).await.is_err());
    assert!(api.delete_guild(GUILD).await.is_err());
    assert!(api.create_invite(GUILD, &CreateInviteRequest::single_use()).await.is_err());
}
