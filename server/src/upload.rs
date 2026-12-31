//! Extrator dos envios de arquivo.
//!
//! Pega uma vaga do semáforo `uploads` **antes** de ler o corpo e a segura até o handler terminar,
//! para que só um punhado de envios ocupe memória ao mesmo tempo: cada corpo fica inteiro na RAM
//! enquanto chega. Sem esse teto, muitos envios abertos ao mesmo tempo somam até estourar a
//! memória do contêiner. A música faz o equivalente com o `music_uploads`, lendo em fluxo.
//!
//! O tamanho máximo de cada corpo continua vindo do `DefaultBodyLimit` de cada rota (corpo grande =
//! 413, pelo caminho normal do axum). Um envio que trava não segura a vaga além de
//! [`UPLOAD_TIMEOUT`].

use std::time::Duration;

use axum::{
    body::Bytes,
    extract::{FromRequest, Request},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use tokio::sync::OwnedSemaphorePermit;

use crate::state::AppState;

/// Quanto um envio pode levar para chegar inteiro antes de a vaga ser liberada. Os arquivos aqui
/// são pequenos (no máximo 2 MB); quem demora mais que isso está só segurando a vaga.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(30);

/// O corpo de um envio de arquivo, já na memória, com a vaga de envio segurada até o fim do
/// handler (o `_permit` é devolvido ao semáforo quando o `Upload` é descartado).
pub struct Upload {
    _permit: OwnedSemaphorePermit,
    pub bytes: Bytes,
}

impl FromRequest<AppState> for Upload {
    type Rejection = Response;

    async fn from_request(req: Request, state: &AppState) -> Result<Self, Response> {
        // A vaga primeiro: a memória do corpo só é reservada com uma vaga na mão.
        let permit = state
            .uploads
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE.into_response())?;
        // Lê pelo caminho normal do axum, que respeita o `DefaultBodyLimit` da rota (413 se passar).
        let bytes = tokio::time::timeout(UPLOAD_TIMEOUT, Bytes::from_request(req, state))
            .await
            .map_err(|_| StatusCode::REQUEST_TIMEOUT.into_response())?
            .map_err(IntoResponse::into_response)?;
        Ok(Self { _permit: permit, bytes })
    }
}
