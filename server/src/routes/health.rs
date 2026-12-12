use axum::{Json, extract::State};
use proto::{HealthResponse, HealthStatus};

use crate::state::AppState;

/// `GET /health`: responde sempre 200 e informa se o banco e o LiveKit (a voz) estão acessíveis.
/// O status só é `ok` com os dois; o monitor externo procura `"status":"ok"` na resposta.
pub async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    let (database, livekit) = tokio::join!(
        async { sqlx::query("SELECT 1").execute(&state.db).await.is_ok() },
        state.livekit_health.up(state.rooms.as_ref()),
    );
    Json(HealthResponse {
        status: if database && livekit { HealthStatus::Ok } else { HealthStatus::Degraded },
        version: env!("CARGO_PKG_VERSION").to_owned(),
        database,
        livekit,
    })
}
