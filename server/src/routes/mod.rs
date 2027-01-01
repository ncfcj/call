mod account;
mod auth;
mod calls;
mod channels;
mod dms;
pub(crate) mod flashbangs;
pub(crate) mod friends;
mod guilds;
mod health;
pub(crate) mod images;
pub(crate) mod messages;
mod music;
mod names;
mod profile;
mod reads;
mod soundboard;
pub(crate) mod sounds;
pub(crate) mod users;
pub(crate) mod voice;

pub use flashbangs::{Flashbangs, known_admins};
pub use voice::{
    expire_unconfirmed, remove_non_members, restore_calls, spawn_presence_sync, sync_presence,
};

use axum::{
    Router,
    extract::{DefaultBodyLimit, Request},
    http::header,
    middleware::{Next, from_fn, map_response},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
};

use crate::{
    error::{AppError, json_errors},
    state::AppState,
    ws,
};

/// Folgado para uma mensagem de 4000 caracteres, mesmo toda escapada no JSON (48 KB).
pub(crate) const MAX_BODY: usize = 64 * 1024;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/verify", post(auth::verify))
        .route("/auth/resend", post(auth::resend))
        .route("/auth/password/forgot", post(auth::forgot_password))
        .route("/auth/password/reset", post(auth::reset_password))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route("/users/@me", get(users::me))
        .route("/users/@me/account", get(account::get))
        .route("/users/@me/display-name", put(names::change_display_name))
        .route("/users/@me/username", put(names::change_username))
        .route("/users/@me/login", put(names::change_login))
        .route("/users/@me/email", put(account::change_email))
        .route("/users/@me/email/verify", post(account::verify_email))
        .route("/users/@me/password", put(account::change_password))
        .route("/users/@me/sessions", get(account::sessions).delete(account::end_other_sessions))
        .route("/users/@me/sessions/{id}", delete(account::end_session))
        .route("/users/@me/reads", get(reads::list))
        .route("/users/@me/guilds", get(guilds::list_mine))
        .route("/users/@me/sounds", get(sounds::mine))
        .route(
            "/users/@me/sounds/{kind}",
            put(sounds::upload)
                .layer(DefaultBodyLimit::max(proto::sound::MAX_BYTES))
                .delete(sounds::reset),
        )
        .route("/user-sounds/{id}", get(sounds::get))
        // Como a da música, estas duas rotas leem o corpo elas mesmas.
        .route("/users/@me/avatar", put(profile::set_avatar).delete(profile::remove_avatar))
        .route("/users/@me/banner", put(profile::set_banner).delete(profile::remove_banner))
        .route("/users/@me/profile", patch(profile::update))
        .route("/users/@me/status", put(profile::set_status))
        .route("/users/{id}/profile", get(profile::get))
        .route("/avatars/{id}", get(profile::avatar))
        .route("/banners/{id}", get(profile::banner))
        // O mesmo caminho: no `POST`, o id é o da pessoa; no `GET`, o da flashbang.
        .route(
            "/flashbangs/{id}",
            post(flashbangs::throw)
                .layer(DefaultBodyLimit::max(proto::flash::MAX_BYTES))
                .get(flashbangs::image),
        )
        .route("/friends", get(friends::list))
        .route("/friends/requests", post(friends::request))
        .route("/friends/requests/{user}", delete(friends::cancel))
        .route("/friends/requests/{user}/accept", post(friends::accept))
        .route("/friends/{user}", delete(friends::unfriend))
        .route("/dms", get(dms::list).post(dms::open))
        .route("/dms/{id}/call", post(calls::place))
        .route("/dms/{id}/call/accept", post(calls::accept))
        .route("/dms/{id}/call/decline", post(calls::decline))
        .route("/dms/{id}/call/end", post(calls::end))
        .route("/guilds", post(guilds::create))
        .route("/guilds/{id}", get(guilds::get).patch(guilds::update).delete(guilds::delete))
        .route("/guilds/{id}/members", get(guilds::members))
        .route("/guilds/{id}/members/@me", delete(guilds::leave))
        .route("/guilds/{id}/members/{user}", delete(guilds::kick))
        .route("/guilds/{id}/members/{user}/role", put(guilds::set_role))
        .route(
            "/guilds/{id}/members/{user}/timeout",
            put(guilds::set_timeout).delete(guilds::clear_timeout),
        )
        .route("/guilds/{id}/moderation", patch(guilds::update_moderation))
        .route(
            "/guilds/{id}/sounds",
            post(soundboard::add)
                .layer(DefaultBodyLimit::max(proto::soundboard::MAX_BYTES))
                .get(soundboard::list),
        )
        .route(
            "/guilds/{id}/sounds/{sound}",
            get(soundboard::get).patch(soundboard::rename).delete(soundboard::remove),
        )
        .route("/guilds/{id}/sounds/{sound}/play", post(soundboard::play))
        // A rota lê o corpo ela mesma, até o teto da faixa: assim o envio espera a vez antes de ocupar
        // memória.
        .route("/guilds/{id}/music", get(music::list).post(music::add))
        .route("/guilds/{id}/music/player", post(music::command))
        .route("/guilds/{id}/music/{track}", get(music::get).delete(music::remove))
        .route("/guilds/{id}/owner", put(guilds::transfer))
        .route("/guilds/{id}/invites", get(guilds::list_invites).post(guilds::create_invite))
        .route("/guilds/{id}/invites/{code}", delete(guilds::revoke_invite))
        .route("/guilds/{id}/channels", get(channels::list).post(channels::create))
        .route("/invites/{code}", post(guilds::join))
        .route("/channels/{id}", patch(channels::update).delete(channels::delete))
        .route("/channels/{id}/messages", get(messages::list).post(messages::create))
        .route(
            "/channels/{id}/messages/{message}",
            patch(messages::update).delete(messages::delete),
        )
        // Como a da foto de perfil, esta rota lê o corpo ela mesma.
        .route("/channels/{id}/images", post(images::upload))
        .route("/images/{id}", get(images::get))
        .route("/images/{id}/thumb", get(images::thumb))
        .route("/channels/{id}/read", put(reads::mark))
        .route(
            "/channels/{id}/restrictions",
            get(channels::get_restrictions).put(channels::put_restrictions),
        )
        .route("/channels/{id}/voice/nexus-token", post(voice::nexus_token))
        .route("/channels/{id}/voice/participants/{user}", delete(voice::remove_participant))
        .route("/nexus/avisos", post(voice::nexus_avisos))
        .route("/nexus/rtc", get(voice::nexus_rtc))
        .route("/ws/ticket", post(ws::ticket))
        .route("/ws", get(ws::upgrade))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(from_fn(refuse_browsers))
        .layer(map_response(json_errors))
        .with_state(state)
}

/// Só os apps falam com a API, e eles não mandam `Origin`. Quem manda é o navegador, em nome de um
/// site: sem esta checagem, um site qualquer dispararia pedidos à API pelo navegador de quem o
/// visita. Vale também para o WebSocket.
async fn refuse_browsers(req: Request, next: Next) -> Response {
    if req.headers().contains_key(header::ORIGIN) {
        return AppError::Forbidden("origem não permitida").into_response();
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::StatusCode, routing::post};
    use tower::ServiceExt;

    use super::*;

    async fn status(origin: Option<&str>) -> StatusCode {
        let app =
            Router::new().route("/auth/logout", post(|| async {})).layer(from_fn(refuse_browsers));
        let mut req = Request::builder().method("POST").uri("/auth/logout");
        if let Some(origin) = origin {
            req = req.header(header::ORIGIN, origin);
        }
        app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().status()
    }

    #[tokio::test]
    async fn only_clients_without_origin_reach_the_routes() {
        assert_eq!(status(None).await, StatusCode::OK, "os apps, sem Origin");
        for origin in ["https://site-malicioso.example", "null", "http://localhost:8080"] {
            assert_eq!(status(Some(origin)).await, StatusCode::FORBIDDEN, "{origin}");
        }
    }
}
