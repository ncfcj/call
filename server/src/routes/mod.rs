mod auth;
mod calls;
mod channels;
mod dms;
pub(crate) mod flashbangs;
pub(crate) mod friends;
mod guilds;
mod health;
pub(crate) mod messages;
mod reads;
mod soundboard;
pub(crate) mod sounds;
pub(crate) mod users;
pub(crate) mod voice;
mod web;

pub use flashbangs::{Flashbangs, known_admins};
pub use voice::{restore_calls, spawn_presence_sync, sync_presence};

use std::sync::Arc;

use axum::{
    Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderValue, header},
    middleware::{Next, from_fn_with_state, map_response},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
};

pub use web::serve_web;

use crate::{
    error::{AppError, json_errors},
    state::AppState,
    ws,
};

/// Folgado para uma mensagem de 4000 caracteres, mesmo toda escapada no JSON (48 KB).
pub(crate) const MAX_BODY: usize = 64 * 1024;

pub fn router(state: AppState) -> Router {
    let origins = state.web_origins.clone();
    Router::new()
        .route("/health", get(health::health))
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route("/users/@me", get(users::me))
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
        .route("/guilds/{id}/owner", put(guilds::transfer))
        .route("/guilds/{id}/invites", get(guilds::list_invites).post(guilds::create_invite))
        .route("/guilds/{id}/invites/{code}", delete(guilds::revoke_invite))
        .route("/guilds/{id}/channels", get(channels::list).post(channels::create))
        .route("/invites/{code}", post(guilds::join))
        .route("/channels/{id}", patch(channels::update).delete(channels::delete))
        .route("/channels/{id}/messages", get(messages::list).post(messages::create))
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
        .layer(from_fn_with_state(origins, known_origin))
        .layer(map_response(json_errors))
        .with_state(state)
}

/// Só o app web (as origens do `WEB_ORIGIN`) e clients fora do navegador, como o app desktop,
/// que não mandam `Origin`, chegam às rotas. O CORS só impede o navegador de **ler** a resposta:
/// sem esta checagem, um site qualquer ainda dispararia um `POST` simples com o cookie (o logout,
/// por exemplo). Vale também para o WebSocket, que o CORS não cobre.
async fn known_origin(
    State(origins): State<Arc<Vec<HeaderValue>>>,
    req: Request,
    next: Next,
) -> Response {
    match req.headers().get(header::ORIGIN) {
        Some(origin) if !origins.contains(origin) => {
            AppError::Forbidden("origem não permitida").into_response()
        }
        _ => next.run(req).await,
    }
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::StatusCode, routing::post};
    use tower::ServiceExt;

    use super::*;

    async fn status(origin: Option<&str>) -> StatusCode {
        let origins = Arc::new(vec![HeaderValue::from_static("http://localhost:8080")]);
        let app = Router::new()
            .route("/auth/logout", post(|| async {}))
            .layer(from_fn_with_state(origins, known_origin));
        let mut req = Request::builder().method("POST").uri("/auth/logout");
        if let Some(origin) = origin {
            req = req.header(header::ORIGIN, origin);
        }
        app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap().status()
    }

    #[tokio::test]
    async fn only_the_web_app_and_clients_without_origin_reach_the_routes() {
        assert_eq!(status(None).await, StatusCode::OK, "app desktop, sem Origin");
        assert_eq!(status(Some("http://localhost:8080")).await, StatusCode::OK, "app web");
        for origin in ["https://site-malicioso.example", "null", "http://localhost:8081"] {
            assert_eq!(status(Some(origin)).await, StatusCode::FORBIDDEN, "{origin}");
        }
    }
}
