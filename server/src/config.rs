use std::net::SocketAddr;

use anyhow::{Context, bail};
use axum::http::HeaderName;

/// Configuração lida das variáveis de ambiente (ou do `.env` em desenvolvimento).
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    /// Endereços em que o servidor escuta. Em desenvolvimento, IPv4 e IPv6 do loopback: o
    /// `localhost` resolve primeiro para `::1`, e o Firefox não tenta o `127.0.0.1` depois.
    pub bind_addrs: Vec<SocketAddr>,
    /// Segredo HS256 dos access tokens. Pelo menos 32 bytes.
    pub jwt_secret: String,
    /// `Secure` no cookie de refresh. Só desligue em desenvolvimento sem HTTPS.
    pub cookie_secure: bool,
    /// Nexus, a voz, a tela e a câmera: só com `NEXUS_URL` e `NEXUS_SEGREDO` juntos. Sem ele, o
    /// servidor sobe sem chamada.
    pub nexus: Option<crate::nexus::Nexus>,
    /// Dias até uma mensagem ser apagada de vez.
    pub message_ttl_days: u32,
    /// Header em que o proxy da hospedagem escreve o IP do client.
    pub client_ip_header: Option<HeaderName>,
    /// Código exigido para criar conta. Sem ele, o cadastro é aberto.
    pub signup_code: Option<String>,
    /// Os logins dos administradores do Call, já normalizados. Vazia, ninguém é.
    pub admin_logins: Vec<String>,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// Lê a configuração por uma função de consulta (o ambiente, ou um mapa nos testes).
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> anyhow::Result<Self> {
        let database_url = var("DATABASE_URL").context("defina DATABASE_URL")?;

        let bind_addrs = var("BIND_ADDR")
            .unwrap_or_else(|| "127.0.0.1:3000,[::1]:3000".to_owned())
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                s.parse().with_context(|| format!("BIND_ADDR inválido: {s} (ex.: 127.0.0.1:3000)"))
            })
            .collect::<anyhow::Result<Vec<SocketAddr>>>()?;
        if bind_addrs.is_empty() {
            bail!("BIND_ADDR precisa de pelo menos um endereço");
        }

        let jwt_secret = var("JWT_SECRET").context("defina JWT_SECRET")?;
        if jwt_secret.len() < 32 {
            bail!("JWT_SECRET precisa ter pelo menos 32 caracteres");
        }

        let cookie_secure = match var("COOKIE_SECURE").as_deref() {
            None | Some("true") => true,
            Some("false") => false,
            Some(other) => bail!("COOKIE_SECURE deve ser true ou false, não {other:?}"),
        };

        let nexus = match (var("NEXUS_URL"), var("NEXUS_SEGREDO")) {
            (None, None) => None,
            (Some(url), Some(segredo)) if segredo.len() >= 32 => {
                let nexus = crate::nexus::Nexus::new(url, segredo.into_bytes());
                Some(match var("NEXUS_INTERNO") {
                    Some(interno) => nexus.com_interno(interno),
                    None => nexus,
                })
            }
            (Some(_), Some(_)) => bail!("NEXUS_SEGREDO precisa ter pelo menos 32 caracteres"),
            _ => bail!("defina NEXUS_URL e NEXUS_SEGREDO juntos (ou nenhum dos dois)"),
        };

        // Zero ou um valor ilegível não pode virar "apague tudo".
        let message_ttl_days = match var("MESSAGE_TTL_DAYS") {
            None => 30,
            Some(days) => {
                days.parse().ok().filter(|days| (1..=36_500).contains(days)).with_context(|| {
                    format!("MESSAGE_TTL_DAYS deve ficar entre 1 e 36500, não {days:?}")
                })?
            }
        };

        let client_ip_header = var("CLIENT_IP_HEADER")
            .map(|name| {
                name.parse().with_context(|| format!("CLIENT_IP_HEADER inválido: {name:?}"))
            })
            .transpose()?;

        // O endereço público do servidor. O Render define o dele.
        let public_url = var("WEB_ORIGIN").or_else(|| var("RENDER_EXTERNAL_URL"));
        let signup_code = var("SIGNUP_CODE");
        match &signup_code {
            Some(code) if code.trim().len() < 16 => {
                bail!("SIGNUP_CODE precisa ter pelo menos 16 caracteres")
            }
            // Na internet (endereço https, no Render ou fora dele), esquecer a variável não pode
            // abrir o cadastro.
            None if public_url.is_some_and(|url| url.contains("https://")) => {
                bail!("defina SIGNUP_CODE")
            }
            _ => {}
        }

        let admin_logins = var("ADMIN_LOGIN")
            .unwrap_or_default()
            .split(',')
            .map(proto::auth::normalize_username)
            .filter(|login| !login.is_empty())
            .collect();

        Ok(Self {
            database_url,
            bind_addrs,
            jwt_secret,
            cookie_secure,
            nexus,
            message_ttl_days,
            client_ip_header,
            signup_code: signup_code.map(|code| code.trim().to_owned()),
            admin_logins,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    const SECRET: &str = "segredo-de-teste-com-mais-de-32-bytes";

    fn base() -> HashMap<&'static str, String> {
        HashMap::from([
            ("DATABASE_URL", "postgres://x".to_owned()),
            ("JWT_SECRET", SECRET.to_owned()),
        ])
    }

    fn load(vars: &HashMap<&str, String>) -> anyhow::Result<Config> {
        Config::from_vars(|name| vars.get(name).cloned())
    }

    fn err(vars: &HashMap<&str, String>) -> String {
        format!("{:#}", load(vars).unwrap_err())
    }

    #[test]
    fn defaults_listen_on_both_loopbacks() {
        let c = load(&base()).unwrap();
        let addrs: Vec<String> = c.bind_addrs.iter().map(ToString::to_string).collect();
        assert_eq!(addrs, ["127.0.0.1:3000", "[::1]:3000"]);
        assert!(c.cookie_secure, "Secure por padrão");
        assert!(c.nexus.is_none(), "sem o Nexus, sem chamada");
        assert_eq!(c.database_url, "postgres://x");
        assert_eq!(c.jwt_secret, SECRET);
    }

    #[test]
    fn lists_are_split_on_commas_and_trimmed() {
        let mut v = base();
        v.insert("BIND_ADDR", " 0.0.0.0:80 , ,[::]:80 ".into());
        assert_eq!(load(&v).unwrap().bind_addrs.len(), 2);
    }

    #[test]
    fn invalid_values_are_rejected_with_a_clear_message() {
        let cases = [
            ("BIND_ADDR", "localhost", "BIND_ADDR inválido"),
            ("BIND_ADDR", " , ", "pelo menos um endereço"),
            ("CLIENT_IP_HEADER", "com espaço", "CLIENT_IP_HEADER inválido"),
            ("SIGNUP_CODE", "", "16 caracteres"),
            ("SIGNUP_CODE", "quinze-letras-1", "16 caracteres"),
            ("RENDER_EXTERNAL_URL", "https://x.onrender.com", "defina SIGNUP_CODE"),
            // Fora do Render (o PC de casa, uma VM), o endereço https também exige o código.
            (
                "WEB_ORIGIN",
                "http://localhost:8080, https://call.exemplo.com.br",
                "defina SIGNUP_CODE",
            ),
            ("JWT_SECRET", "curto", "32 caracteres"),
            ("COOKIE_SECURE", "sim", "true ou false"),
            ("MESSAGE_TTL_DAYS", "0", "entre 1 e 36500"),
            // Uma data tão longe estouraria a conta e derrubaria o expurgo.
            ("MESSAGE_TTL_DAYS", "4000000000", "entre 1 e 36500"),
            ("MESSAGE_TTL_DAYS", "-1", "entre 1 e 36500"),
            ("MESSAGE_TTL_DAYS", "", "entre 1 e 36500"),
            ("NEXUS_URL", "wss://nexus.exemplo/rtc", "juntos"),
            ("NEXUS_SEGREDO", "segredo-do-nexus-com-mais-de-32-bytes", "juntos"),
        ];
        for (name, value, expected) in cases {
            let mut v = base();
            v.insert(name, value.into());
            let message = err(&v);
            assert!(message.contains(expected), "{name}={value:?}: {message}");
        }
    }

    #[test]
    fn nexus_is_optional_and_needs_a_long_secret() {
        assert!(load(&base()).unwrap().nexus.is_none(), "sem o Nexus por padrão");
        let mut v = base();
        v.insert("NEXUS_URL", "wss://nexus.exemplo/rtc".into());
        v.insert("NEXUS_SEGREDO", "curto".into());
        assert!(err(&v).contains("32 caracteres"));
        v.insert("NEXUS_SEGREDO", "segredo-do-nexus-com-mais-de-32-bytes".into());
        let nexus = load(&v).unwrap().nexus.unwrap();
        assert_eq!(nexus.url, "wss://nexus.exemplo/rtc");
        assert_eq!(nexus.interno, "ws://nexus:7890/rtc", "o nexus do compose por padrão");
        v.insert("NEXUS_INTERNO", "ws://127.0.0.1:7890/rtc".into());
        assert_eq!(load(&v).unwrap().nexus.unwrap().interno, "ws://127.0.0.1:7890/rtc");
    }

    #[test]
    fn required_variables_must_exist() {
        for name in ["DATABASE_URL", "JWT_SECRET"] {
            let mut v = base();
            v.remove(name);
            assert!(err(&v).contains(name), "faltando {name}");
        }
    }

    #[test]
    fn cookie_secure_can_be_turned_off_for_development() {
        let mut v = base();
        v.insert("COOKIE_SECURE", "false".into());
        assert!(!load(&v).unwrap().cookie_secure);
        v.insert("COOKIE_SECURE", "true".into());
        assert!(load(&v).unwrap().cookie_secure);
    }

    #[test]
    fn admins_are_nobody_by_default_and_the_logins_are_normalized() {
        let admins = |value: &str| {
            let mut v = base();
            v.insert("ADMIN_LOGIN", value.into());
            load(&v).unwrap().admin_logins
        };
        assert!(load(&base()).unwrap().admin_logins.is_empty());
        assert!(admins(" , ").is_empty(), "vazio é ninguém");
        assert_eq!(admins(" Ana.Login "), ["ana.login"]);
        assert_eq!(admins("ana, Bia ,,caio"), ["ana", "bia", "caio"]);
    }

    #[test]
    fn messages_last_30_days_by_default() {
        let mut v = base();
        assert_eq!(load(&v).unwrap().message_ttl_days, 30);
        v.insert("MESSAGE_TTL_DAYS", "1".into());
        assert_eq!(load(&v).unwrap().message_ttl_days, 1);
    }

    #[test]
    fn a_published_server_starts_with_the_signup_code() {
        let mut v = base();
        let c = load(&v).unwrap();
        assert_eq!((c.client_ip_header, c.signup_code), (None, None));
        v.insert("SIGNUP_CODE", " codigo-com-16-ab\n".into());
        v.insert("RENDER_EXTERNAL_URL", "https://x.onrender.com".into());
        v.insert("CLIENT_IP_HEADER", "CF-Connecting-IP".into());
        let c = load(&v).unwrap();
        assert_eq!(c.client_ip_header.unwrap(), "cf-connecting-ip");
        assert_eq!(c.signup_code.as_deref(), Some("codigo-com-16-ab"));
        v.remove("SIGNUP_CODE");
        v.insert("WEB_ORIGIN", "http://localhost:3000".into());
        assert!(load(&v).is_ok(), "WEB_ORIGIN ganha, e sem https o cadastro pode ser aberto");
    }

    #[test]
    fn secret_of_exactly_32_bytes_is_enough() {
        let mut v = base();
        v.insert("JWT_SECRET", "a".repeat(32));
        assert!(load(&v).is_ok());
        v.insert("JWT_SECRET", "a".repeat(31));
        assert!(load(&v).is_err());
    }
}
