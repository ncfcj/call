//! O Nexus, a mídia própria que vai substituir o LiveKit (repositório `ncfcj/nexus`). Enquanto o
//! desktop não fala com ele, o Call só emite o token de entrada e recebe os avisos de entrou e
//! saiu, para testar o servidor de mídia no PC com os bots dele.
//!
//! O token é um JWT HS256 comum (`sub`, `name`, `sala`, `publicar`, `exp`), assinado com o
//! `NEXUS_SEGREDO`, que o servidor do Nexus também tem. Os avisos vêm assinados com o mesmo
//! segredo: HMAC-SHA256 do corpo, em base64 url sem preenchimento, no cabeçalho
//! [`CABECALHO_ASSINATURA`].

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use proto::{ChannelId, User};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

/// O cabeçalho com a assinatura dos avisos do Nexus.
pub const CABECALHO_ASSINATURA: &str = "x-nexus-assinatura";

/// Validade do token, igual à do LiveKit: só precisa durar até o client conectar.
pub const NEXUS_TOKEN_TTL: Duration = Duration::from_secs(5 * 60);

/// Onde os clients conectam e o segredo dividido com o servidor do Nexus.
#[derive(Clone)]
pub struct Nexus {
    pub url: String,
    segredo: Vec<u8>,
}

impl std::fmt::Debug for Nexus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Sem o segredo, para não vazar em logs.
        f.debug_struct("Nexus").field("url", &self.url).finish_non_exhaustive()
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

/// Um aviso do Nexus.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "evento", rename_all = "snake_case")]
pub enum Aviso {
    Entrou { sala: String, identidade: String, quando: u64 },
    Saiu { sala: String, identidade: String, quando: u64 },
}

impl Nexus {
    pub fn new(url: impl Into<String>, segredo: impl Into<Vec<u8>>) -> Self {
        Self { url: url.into(), segredo: segredo.into() }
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
        let user =
            User { id: UserId(Uuid::nil()), username: "ana".into(), display_name: "Ana".into() };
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
            Some(Aviso::Entrou { sala: "s".into(), identidade: "42".into(), quando: 1 })
        );
        assert_eq!(nexus.receber_aviso(b"{}", assinatura), None, "corpo trocado");
        assert_eq!(nexus.receber_aviso(corpo, "AAAA"), None, "assinatura errada");
    }
}
