use std::net::SocketAddr;

use anyhow::{Context, bail};
use axum::http::{HeaderName, HeaderValue, Method, header};
use tower_http::cors::{AllowOrigin, CorsLayer};

/// Configuração lida das variáveis de ambiente (ou do `.env` em desenvolvimento).
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    /// Endereços em que o servidor escuta. Em desenvolvimento, IPv4 e IPv6 do loopback: o
    /// `localhost` resolve primeiro para `::1`, e o Firefox não tenta o `127.0.0.1` depois.
    pub bind_addrs: Vec<SocketAddr>,
    pub web_origins: Vec<HeaderValue>,
    /// Segredo HS256 dos access tokens. Pelo menos 32 bytes.
    pub jwt_secret: String,
    /// `Secure` no cookie de refresh. Só desligue em desenvolvimento sem HTTPS.
    pub cookie_secure: bool,
    /// Nexus, a voz, a tela e a câmera: só com `NEXUS_URL` e `NEXUS_SEGREDO` juntos. Sem ele, o
    /// servidor sobe sem chamada.
    pub nexus: Option<crate::nexus::Nexus>,
    /// Dias até uma mensagem ser apagada de vez.
    pub message_ttl_days: u32,
    /// Pasta do client compilado, para servir na mesma origem da API.
    pub web_dir: Option<String>,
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

        let web_origins = var("WEB_ORIGIN")
            // O Render define a URL pública do serviço, que é também a do client.
            .or_else(|| var("RENDER_EXTERNAL_URL"))
            // O `trunk serve --open` pode abrir a página por qualquer um destes.
            .unwrap_or_else(|| {
                "http://localhost:8080,http://127.0.0.1:8080,http://[::1]:8080".to_owned()
            })
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| HeaderValue::from_str(s).with_context(|| format!("origem inválida: {s}")))
            .collect::<anyhow::Result<Vec<_>>>()?;
        if web_origins.is_empty() {
            bail!("WEB_ORIGIN precisa de pelo menos uma origem");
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

        let signup_code = var("SIGNUP_CODE");
        match &signup_code {
            Some(code) if code.trim().len() < 16 => {
                bail!("SIGNUP_CODE precisa ter pelo menos 16 caracteres")
            }
            // Na internet (origem https, no Render ou fora dele), esquecer a variável não pode
            // abrir o cadastro.
            None if web_origins.iter().any(|o| o.as_bytes().starts_with(b"https://")) => {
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
            web_origins,
            jwt_secret,
            cookie_secure,
            nexus,
            message_ttl_days,
            web_dir: var("WEB_DIR"),
            client_ip_header,
            signup_code: signup_code.map(|code| code.trim().to_owned()),
            admin_logins,
        })
    }

    /// CORS restrito às origens do client. Lembrete: CORS não protege WebSocket;
    /// o handler de WS valida o header `Origin` por conta própria.
    pub fn cors_layer(&self) -> CorsLayer {
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(self.web_origins.clone()))
            .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::DELETE])
            .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
            .allow_credentials(true)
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
    fn defaults_listen_on_both_loopbacks_and_accept_the_dev_origins() {
        let c = load(&base()).unwrap();
        let addrs: Vec<String> = c.bind_addrs.iter().map(ToString::to_string).collect();
        assert_eq!(addrs, ["127.0.0.1:3000", "[::1]:3000"]);
        let origins: Vec<&str> = c.web_origins.iter().map(|o| o.to_str().unwrap()).collect();
        assert_eq!(
            origins,
            ["http://localhost:8080", "http://127.0.0.1:8080", "http://[::1]:8080"]
        );
        assert!(c.cookie_secure, "Secure por padrão");
        assert!(c.nexus.is_none(), "sem o Nexus, sem chamada");
        assert_eq!(c.database_url, "postgres://x");
        assert_eq!(c.jwt_secret, SECRET);
    }

    #[test]
    fn lists_are_split_on_commas_and_trimmed() {
        let mut v = base();
        v.insert("BIND_ADDR", " 0.0.0.0:80 , ,[::]:80 ".into());
        v.insert("WEB_ORIGIN", "https://a.dev, https://b.dev".into());
        v.insert("SIGNUP_CODE", "codigo-com-16-ab".into());
        let c = load(&v).unwrap();
        assert_eq!(c.bind_addrs.len(), 2);
        let origins: Vec<&str> = c.web_origins.iter().map(|o| o.to_str().unwrap()).collect();
        assert_eq!(origins, ["https://a.dev", "https://b.dev"]);
    }

    #[test]
    fn invalid_values_are_rejected_with_a_clear_message() {
        let cases = [
            ("BIND_ADDR", "localhost", "BIND_ADDR inválido"),
            ("BIND_ADDR", " , ", "pelo menos um endereço"),
            ("WEB_ORIGIN", "http://a\nb", "origem inválida"),
            ("WEB_ORIGIN", ",", "pelo menos uma origem"),
            ("CLIENT_IP_HEADER", "com espaço", "CLIENT_IP_HEADER inválido"),
            ("SIGNUP_CODE", "", "16 caracteres"),
            ("SIGNUP_CODE", "quinze-letras-1", "16 caracteres"),
            ("RENDER_EXTERNAL_URL", "https://x.onrender.com", "defina SIGNUP_CODE"),
            // Fora do Render (o PC de casa, uma VM), a origem https também exige o código.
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
    fn render_serves_the_client_on_its_own_public_url() {
        let mut v = base();
        let c = load(&v).unwrap();
        assert_eq!((c.web_dir, c.client_ip_header, c.signup_code), (None, None, None));
        v.insert("SIGNUP_CODE", " codigo-com-16-ab\n".into());
        v.insert("RENDER_EXTERNAL_URL", "https://x.onrender.com".into());
        v.insert("WEB_DIR", "/web".into());
        v.insert("CLIENT_IP_HEADER", "CF-Connecting-IP".into());
        let c = load(&v).unwrap();
        assert_eq!(c.web_origins, ["https://x.onrender.com"]);
        assert_eq!(c.web_dir.as_deref(), Some("/web"));
        assert_eq!(c.client_ip_header.unwrap(), "cf-connecting-ip");
        assert_eq!(c.signup_code.as_deref(), Some("codigo-com-16-ab"));
        v.insert("WEB_ORIGIN", "https://a.dev".into());
        assert_eq!(load(&v).unwrap().web_origins, ["https://a.dev"], "WEB_ORIGIN ganha");
    }

    #[test]
    fn secret_of_exactly_32_bytes_is_enough() {
        let mut v = base();
        v.insert("JWT_SECRET", "a".repeat(32));
        assert!(load(&v).is_ok());
        v.insert("JWT_SECRET", "a".repeat(31));
        assert!(load(&v).is_err());
    }

    async fn preflight(c: &Config, origin: &str) -> Option<String> {
        use axum::{Router, body::Body, http::Request, routing::post};
        use tower::ServiceExt;
        let app = Router::new().route("/auth/login", post(|| async {})).layer(c.cors_layer());
        let req = Request::builder()
            .method("OPTIONS")
            .uri("/auth/login")
            .header("Origin", origin)
            .header("Access-Control-Request-Method", "POST")
            .header("Access-Control-Request-Headers", "content-type,authorization")
            .body(Body::empty())
            .unwrap();
        let res = app.oneshot(req).await.unwrap();
        let get = |name| res.headers().get(name).map(|v| v.to_str().unwrap().to_owned());
        assert!(
            get("access-control-allow-origin").is_none()
                || get("access-control-allow-credentials").as_deref() == Some("true")
        );
        get("access-control-allow-origin")
    }

    #[tokio::test]
    async fn cors_accepts_only_the_configured_origins_with_credentials() {
        let c = load(&base()).unwrap();
        for origin in ["http://localhost:8080", "http://127.0.0.1:8080", "http://[::1]:8080"] {
            assert_eq!(preflight(&c, origin).await.as_deref(), Some(origin));
        }
        assert_eq!(preflight(&c, "https://site-malicioso.example").await, None);
    }
}
