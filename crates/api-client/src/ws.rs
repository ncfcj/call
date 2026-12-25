//! Conexão WebSocket, sobre o `tokio-tungstenite`.
//!
//! [`connect`] abre o socket e devolve duas metades tipadas: um `Sink` de [`ClientEvent`] e um
//! `Stream` de [`ServerEvent`]. O stream termina quando a conexão cai; reconectar é com quem
//! chama.

use futures::{Sink, SinkExt, StreamExt};
use proto::{ClientEvent, ServerEvent};
use tokio_tungstenite::tungstenite::{Error as SocketError, Message};

use crate::{ApiClient, ApiError};

/// Os eventos do servidor. O stream é `Send`, para rodar no runtime do tokio.
pub type Events = futures::stream::BoxStream<'static, ServerEvent>;

#[derive(Debug, thiserror::Error)]
pub enum WsError {
    /// O ticket não saiu (ex.: sessão expirada).
    #[error(transparent)]
    Api(#[from] ApiError),
    #[error("{0}")]
    Socket(#[from] SocketError),
}

/// Pede um ticket e abre o WebSocket. As metades não emprestam o `api` (`use<>`), então podem ir
/// para tarefas separadas.
pub async fn connect(
    api: &ApiClient,
) -> Result<(impl Sink<ClientEvent, Error = WsError> + use<>, Events), WsError> {
    let ticket = api.ws_ticket().await?;
    let url = api.ws_url(&ticket.ticket);
    let (socket, _) = tokio_tungstenite::connect_async(url.as_str()).await?;
    let (sink, stream) = socket.split();

    let sink = sink.sink_map_err(WsError::from).with(|event: ClientEvent| async move {
        let json = serde_json::to_string(&event).expect("ClientEvent sempre serializa");
        Ok::<_, WsError>(Message::Text(json.into()))
    });

    // Para no primeiro erro (conexão caiu) e ignora o que não for um evento conhecido.
    let stream =
        stream.take_while(|msg| futures::future::ready(msg.is_ok())).filter_map(|msg| async move {
            match msg {
                Ok(Message::Text(text)) => serde_json::from_str::<ServerEvent>(&text).ok(),
                _ => None,
            }
        });
    Ok((sink, stream.boxed()))
}
