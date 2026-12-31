//! O Nexus, a mídia própria (repositório `ncfcj/nexus`): voz, tela e câmera. O Call emite o token
//! de entrada, recebe os avisos de entrou e saiu (a lista de quem está na voz) e pede ao Nexus,
//! por `POST /call`, para tirar alguém da sala e para dizer quem está em cada uma.
//!
//! Os apps não falam com o Nexus direto: abrem `/nexus/rtc` no próprio Call, que repassa a
//! sinalização ([`repassar`]) para o Nexus dentro do compose. Assim o Nexus não precisa de nome
//! próprio no túnel. A mídia não passa por aqui: vai em UDP direto ao Nexus.
//!
//! O token é um JWT HS256 comum (`sub`, `name`, `sala`, `publicar`, `exp`), assinado com o
//! `NEXUS_SEGREDO`, que o servidor do Nexus também tem. Os avisos vêm assinados com o mesmo
//! segredo: HMAC-SHA256 do corpo, em base64 url sem preenchimento, no cabeçalho
//! [`CABECALHO_ASSINATURA`]. Os pedidos do Call ao Nexus vão assinados do mesmo jeito, com a hora
//! (`quando`) dentro: o Nexus recusa um pedido com mais de um minuto.

use std::{
    future::Future,
    pin::Pin,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::extract::ws::{self, WebSocket};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use proto::{ChannelId, User, UserId};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::net::TcpStream;
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{self, protocol::WebSocketConfig},
};

/// A sinalização aberta com o Nexus.
pub type Interno = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Quanto esperar o Nexus aceitar a conexão.
const PRAZO_PARA_CONECTAR: Duration = Duration::from_secs(5);

/// O cabeçalho com a assinatura dos avisos do Nexus.
pub const CABECALHO_ASSINATURA: &str = "x-nexus-assinatura";

/// Quanto esperar a resposta de um pedido ao Nexus.
const PRAZO_DO_PEDIDO: Duration = Duration::from_secs(5);

/// Validade do token: só precisa durar até o client conectar.
pub const NEXUS_TOKEN_TTL: Duration = Duration::from_secs(5 * 60);

/// De quanto em quanto tempo mandar um ping ao app pela sinalização. O túnel da Cloudflare fecha
/// o WebSocket depois de uns 100 s sem nada passar, e a sinalização fica quieta enquanto a mídia
/// vai por UDP: sem o ping, todo mundo caía da chamada uns 2 minutos depois do último aviso.
pub const PING_PADRAO: Duration = Duration::from_secs(20);

/// Onde o Nexus fica dentro do compose, se o `NEXUS_INTERNO` não disser outro.
pub const NEXUS_INTERNO_PADRAO: &str = "ws://nexus:7890/rtc";

/// O maior texto da sinalização: uma oferta com muitas faixas fica em dezenas de KB.
pub const MAX_MENSAGEM: usize = 1024 * 1024;

/// Onde os clients conectam (`url`, o `/nexus/rtc` deste servidor visto de fora), para onde a
/// sinalização é repassada (`interno`) e o segredo dividido com o servidor do Nexus.
#[derive(Clone)]
pub struct Nexus {
    pub url: String,
    pub interno: String,
    /// De quanto em quanto tempo [`repassar`] manda um ping ao app.
    pub ping: Duration,
    segredo: Vec<u8>,
    http: reqwest::Client,
}

impl std::fmt::Debug for Nexus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Sem o segredo, para não vazar em logs.
        f.debug_struct("Nexus")
            .field("url", &self.url)
            .field("interno", &self.interno)
            .field("ping", &self.ping)
            .finish_non_exhaustive()
    }
}

/// O que vai no token. Os nomes são os que o Nexus espera.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Permissao {
    pub sub: String,
    pub name: String,
    pub sala: String,
    pub publicar: bool,
    pub exp: u64,
}

/// Um aviso do Nexus. `participante` é o id da conexão na sala (zero nas versões que não o
/// mandavam): quem entra de novo ganha outro, e a saída da conexão antiga não tira ninguém.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(tag = "evento", rename_all = "snake_case")]
pub enum Aviso {
    Entrou {
        sala: String,
        identidade: String,
        #[serde(default)]
        participante: u64,
        #[serde(default)]
        quando: u64,
    },
    Saiu {
        sala: String,
        identidade: String,
        #[serde(default)]
        participante: u64,
        #[serde(default)]
        quando: u64,
    },
}

/// Um pedido ao Nexus (`POST /call`). Os nomes são os do `PedidoDoCall` do `nexus-proto`.
#[derive(Debug, Serialize)]
#[serde(tag = "pedido", rename_all = "snake_case")]
enum Pedido<'a> {
    Remover { sala: &'a str, identidade: &'a str, motivo: &'a str, quando: u64 },
    Presenca { quando: u64 },
}

/// A resposta do Nexus a um [`Pedido`].
#[derive(Debug, Deserialize)]
#[serde(tag = "resposta", rename_all = "snake_case")]
enum Resposta {
    Removidos {
        #[allow(dead_code)] // só para o log, se um dia precisar
        quantos: u32,
    },
    Presenca {
        presentes: Vec<Presente>,
    },
}

/// Uma conexão numa sala do Nexus.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Presente {
    pub sala: String,
    pub identidade: String,
    pub participante: u64,
}

fn agora_em_segundos() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or_default()
}

impl Nexus {
    pub fn new(url: impl Into<String>, segredo: impl Into<Vec<u8>>) -> Self {
        Self {
            url: url.into(),
            interno: NEXUS_INTERNO_PADRAO.into(),
            ping: PING_PADRAO,
            segredo: segredo.into(),
            http: reqwest::Client::new(),
        }
    }

    /// Onde mandar os pedidos: o `/call` no mesmo host e porta do [`Nexus::interno`].
    pub fn url_dos_pedidos(&self) -> String {
        let http = if let Some(resto) = self.interno.strip_prefix("wss://") {
            format!("https://{resto}")
        } else if let Some(resto) = self.interno.strip_prefix("ws://") {
            format!("http://{resto}")
        } else {
            self.interno.clone()
        };
        let base = http.trim_end_matches('/');
        let base = base.strip_suffix("/rtc").unwrap_or(base);
        format!("{base}/call")
    }

    fn assinar(&self, corpo: &[u8]) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.segredo)
            .unwrap_or_else(|_| unreachable!("HMAC aceita qualquer chave"));
        mac.update(corpo);
        URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
    }

    async fn pedir(&self, pedido: &Pedido<'_>) -> anyhow::Result<Resposta> {
        let corpo = serde_json::to_vec(pedido)?;
        let resposta = self
            .http
            .post(self.url_dos_pedidos())
            .header("content-type", "application/json")
            .header(CABECALHO_ASSINATURA, self.assinar(&corpo))
            .timeout(PRAZO_DO_PEDIDO)
            .body(corpo)
            .send()
            .await?;
        let status = resposta.status();
        if !status.is_success() {
            anyhow::bail!("o Nexus respondeu {status}");
        }
        Ok(serde_json::from_slice(&resposta.bytes().await?)?)
    }

    /// Tira `user` da sala de `channel`. O app recebe o `motivo` e não entra de novo sozinho.
    pub async fn remover(
        &self,
        channel: ChannelId,
        user: UserId,
        motivo: &str,
    ) -> anyhow::Result<()> {
        let (sala, identidade) = (channel.to_string(), user.to_string());
        let pedido = Pedido::Remover {
            sala: &sala,
            identidade: &identidade,
            motivo,
            quando: agora_em_segundos(),
        };
        match self.pedir(&pedido).await? {
            Resposta::Removidos { .. } => Ok(()),
            outra => anyhow::bail!("resposta inesperada do Nexus: {outra:?}"),
        }
    }

    /// Quem está em cada sala agora.
    pub async fn presenca(&self) -> anyhow::Result<Vec<Presente>> {
        match self.pedir(&Pedido::Presenca { quando: agora_em_segundos() }).await? {
            Resposta::Presenca { presentes } => Ok(presentes),
            outra => anyhow::bail!("resposta inesperada do Nexus: {outra:?}"),
        }
    }

    /// Troca o intervalo do ping ao app (o padrão é [`PING_PADRAO`]).
    #[must_use]
    pub fn com_ping(mut self, ping: Duration) -> Self {
        self.ping = ping;
        self
    }

    /// Troca o endereço interno do Nexus (o padrão é [`NEXUS_INTERNO_PADRAO`]).
    #[must_use]
    pub fn com_interno(mut self, interno: impl Into<String>) -> Self {
        self.interno = interno.into();
        self
    }

    /// Abre a sinalização com o Nexus, antes de aceitar o app, para responder 503 se ele estiver
    /// fora do ar.
    pub async fn conectar(&self) -> anyhow::Result<Interno> {
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_MENSAGEM))
            .max_frame_size(Some(MAX_MENSAGEM));
        let (ws, _) = tokio::time::timeout(
            PRAZO_PARA_CONECTAR,
            tokio_tungstenite::connect_async_with_config(
                self.interno.as_str(),
                Some(config),
                false,
            ),
        )
        .await
        .map_err(|_| anyhow::anyhow!("o Nexus não respondeu em {PRAZO_PARA_CONECTAR:?}"))??;
        Ok(ws)
    }

    /// Token para `user` entrar na sala do canal `channel`, podendo falar.
    pub fn join_token(&self, user: &User, channel: ChannelId) -> anyhow::Result<String> {
        let agora = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let permissao = Permissao {
            sub: user.id.to_string(),
            name: user.display_name.clone(),
            sala: channel.to_string(),
            publicar: true,
            exp: agora + NEXUS_TOKEN_TTL.as_secs(),
        };
        let chave = EncodingKey::from_secret(&self.segredo)
            .map_err(|err| anyhow::anyhow!("chave do Nexus: {err}"))?;
        jsonwebtoken::encode(&Header::new(Algorithm::HS256), &permissao, &chave)
            .map_err(|err| anyhow::anyhow!("não assinou o token do Nexus: {err}"))
    }

    /// Confere a assinatura de um aviso (em tempo constante) e o lê.
    pub fn receber_aviso(&self, corpo: &[u8], assinatura: &str) -> Option<Aviso> {
        let assinatura = URL_SAFE_NO_PAD.decode(assinatura).ok()?;
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.segredo).ok()?;
        mac.update(corpo);
        mac.verify_slice(&assinatura).ok()?;
        serde_json::from_slice(corpo).ok()
    }
}

impl crate::voice::RoomAdmin for Nexus {
    fn remove(
        &self,
        channel: ChannelId,
        user: UserId,
    ) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>> {
        let nexus = self.clone();
        Box::pin(async move { nexus.remover(channel, user, "você saiu da chamada").await })
    }
}

/// Repassa a sinalização entre o app e o Nexus até um dos dois fechar. Texto, binário e o
/// fechamento passam; ping e pong cada lado responde sozinho. Para o túnel não fechar a conexão
/// parada, manda um ping ao app a cada `ping`. O token vai dentro da primeira mensagem e quem
/// confere é o Nexus, então o Call não lê nada do que passa.
pub async fn repassar(app: WebSocket, nexus: Interno, ping: Duration) {
    use futures_util::{SinkExt, StreamExt};

    let (mut para_o_app, mut do_app) = app.split();
    let (mut para_o_nexus, mut do_nexus) = nexus.split();
    let mut relogio = tokio::time::interval_at(tokio::time::Instant::now() + ping, ping);
    relogio.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = relogio.tick() => {
                if para_o_app.send(ws::Message::Ping(Default::default())).await.is_err() {
                    let _ = para_o_nexus.close().await;
                    break;
                }
            }
            msg = do_app.next() => {
                let Some(Ok(msg)) = msg else {
                    let _ = para_o_nexus.close().await;
                    break;
                };
                let Some(msg) = do_app_para_o_nexus(msg) else { continue };
                // Depois de um fechamento, a próxima leitura termina o laço.
                if para_o_nexus.send(msg).await.is_err() {
                    break;
                }
            }
            msg = do_nexus.next() => {
                let Some(Ok(msg)) = msg else {
                    let _ = para_o_app.send(ws::Message::Close(None)).await;
                    break;
                };
                let Some(msg) = do_nexus_para_o_app(msg) else { continue };
                if para_o_app.send(msg).await.is_err() {
                    break;
                }
            }
        }
    }
}

fn do_app_para_o_nexus(msg: ws::Message) -> Option<tungstenite::Message> {
    use tungstenite::protocol::{CloseFrame, frame::coding::CloseCode};
    Some(match msg {
        ws::Message::Text(t) => tungstenite::Message::text(t.as_str()),
        ws::Message::Binary(b) => tungstenite::Message::Binary(b),
        ws::Message::Close(c) => tungstenite::Message::Close(c.map(|c| CloseFrame {
            code: CloseCode::from(c.code),
            reason: c.reason.as_str().into(),
        })),
        ws::Message::Ping(_) | ws::Message::Pong(_) => return None,
    })
}

fn do_nexus_para_o_app(msg: tungstenite::Message) -> Option<ws::Message> {
    Some(match msg {
        tungstenite::Message::Text(t) => ws::Message::text(t.as_str()),
        tungstenite::Message::Binary(b) => ws::Message::Binary(b),
        tungstenite::Message::Close(c) => ws::Message::Close(
            c.map(|c| ws::CloseFrame { code: c.code.into(), reason: c.reason.as_str().into() }),
        ),
        tungstenite::Message::Ping(_)
        | tungstenite::Message::Pong(_)
        | tungstenite::Message::Frame(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use jsonwebtoken::{DecodingKey, Validation};
    use proto::UserId;
    use uuid::Uuid;

    use super::*;

    const SEGREDO: &[u8] = b"segredo-do-nexus-com-mais-de-32-bytes";

    #[test]
    fn token_tem_o_que_o_nexus_le() {
        let nexus = Nexus::new("wss://nexus.exemplo/rtc", SEGREDO);
        let user = User {
            id: UserId(Uuid::nil()),
            username: "ana".into(),
            display_name: "Ana".into(),
            avatar: None,
            status: proto::Status::default(),
        };
        let canal = ChannelId(Uuid::from_u128(7));
        let token = nexus.join_token(&user, canal).unwrap();
        let p = jsonwebtoken::decode::<Permissao>(
            &token,
            &DecodingKey::from_secret(SEGREDO).unwrap(),
            &Validation::new(Algorithm::HS256),
        )
        .unwrap()
        .claims;
        assert_eq!(p.sub, Uuid::nil().to_string());
        assert_eq!(p.name, "Ana");
        assert_eq!(p.sala, canal.to_string());
        assert!(p.publicar);
        let agora = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        assert!((agora + 299..=agora + 301).contains(&p.exp), "vale 5 minutos: {}", p.exp - agora);
        assert_eq!(NEXUS_TOKEN_TTL, Duration::from_secs(300));
    }

    #[test]
    fn debug_nao_mostra_o_segredo() {
        let texto = format!("{:?}", Nexus::new("wss://nexus.exemplo/rtc", SEGREDO));
        assert!(texto.contains("wss://nexus.exemplo/rtc"), "{texto}");
        assert!(!texto.contains("segredo-do-nexus"), "{texto}");
        assert!(texto.contains(NEXUS_INTERNO_PADRAO), "{texto}");
    }

    #[test]
    fn mensagens_passam_iguais() {
        let texto = do_app_para_o_nexus(ws::Message::text("{\"tipo\":\"entrar\"}")).unwrap();
        assert_eq!(texto, tungstenite::Message::text("{\"tipo\":\"entrar\"}"));
        let fim = do_app_para_o_nexus(ws::Message::Close(Some(ws::CloseFrame {
            code: 4001,
            reason: "tchau".into(),
        })))
        .unwrap();
        let tungstenite::Message::Close(Some(fim)) = fim else { panic!("{fim:?}") };
        assert_eq!((u16::from(fim.code), fim.reason.as_str()), (4001, "tchau"));
        assert_eq!(do_app_para_o_nexus(ws::Message::Ping(vec![1].into())), None);

        let volta = do_nexus_para_o_app(tungstenite::Message::Binary(vec![1, 2].into())).unwrap();
        assert_eq!(volta, ws::Message::Binary(vec![1, 2].into()));
        let fim = do_nexus_para_o_app(tungstenite::Message::Close(None)).unwrap();
        assert_eq!(fim, ws::Message::Close(None));
        assert_eq!(do_nexus_para_o_app(tungstenite::Message::Pong(vec![].into())), None);
    }

    #[test]
    fn pedidos_vao_para_o_call_do_nexus() {
        let nexus = Nexus::new("wss://nexus.exemplo/rtc", SEGREDO);
        assert_eq!(nexus.url_dos_pedidos(), "http://nexus:7890/call");
        let nexus = nexus.com_interno("wss://outro:1/rtc/");
        assert_eq!(nexus.url_dos_pedidos(), "https://outro:1/call");
        // A mesma assinatura dos avisos (o teste de baixo).
        let corpo = br#"{"evento":"entrou","sala":"s","identidade":"42","quando":1}"#;
        assert_eq!(nexus.assinar(corpo), "iUMUUCyPmVqCZi8jhY9vnVTJlqoQasKwl5U2p2Lxuwk");
        let pedido = Pedido::Remover { sala: "s", identidade: "i", motivo: "m", quando: 5 };
        assert_eq!(
            serde_json::to_string(&pedido).unwrap(),
            r#"{"pedido":"remover","sala":"s","identidade":"i","motivo":"m","quando":5}"#
        );
        let r: Resposta = serde_json::from_str(
            r#"{"resposta":"presenca","presentes":[{"sala":"s","identidade":"i","participante":3}]}"#,
        )
        .unwrap();
        assert!(matches!(r, Resposta::Presenca { presentes } if presentes[0].participante == 3));
    }

    #[test]
    fn aviso_assinado_pelo_nexus() {
        let nexus = Nexus::new("wss://nexus.exemplo/rtc", SEGREDO);
        let corpo = br#"{"evento":"entrou","sala":"s","identidade":"42","quando":1}"#;
        // HMAC-SHA256 em base64 url sem preenchimento, calculado à parte (Python), como o
        // `token::assinar_aviso` do nexus-proto faz.
        let assinatura = "iUMUUCyPmVqCZi8jhY9vnVTJlqoQasKwl5U2p2Lxuwk";
        assert_eq!(
            nexus.receber_aviso(corpo, assinatura),
            Some(Aviso::Entrou {
                sala: "s".into(),
                identidade: "42".into(),
                participante: 0,
                quando: 1
            })
        );
        assert_eq!(nexus.receber_aviso(b"{}", assinatura), None, "corpo trocado");
        assert_eq!(nexus.receber_aviso(corpo, "AAAA"), None, "assinatura errada");
    }
}
