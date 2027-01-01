//! Os e-mails do Call: o texto de cada um e o envio, pela API HTTPS do Resend (ADR 0004).
//!
//! Nenhum e-mail leva texto escrito por alguém (nem o nome da conta): qualquer um pode pedir um
//! código para o endereço de outra pessoa, e ele não pode virar um recado.

use std::{future::Future, pin::Pin, sync::Arc, time::Duration};

use anyhow::bail;
use serde_json::json;
use uuid::Uuid;

/// Quem manda, sem o `EMAIL_FROM`.
pub const DEFAULT_FROM: &str = "Call <nao-responda@avisos.callserver.com.br>";

const RESEND_URL: &str = "https://api.resend.com/emails";
const TIMEOUT: Duration = Duration::from_secs(15);

/// Quanto esperar antes de cada tentativa.
const ATTEMPTS: [Duration; 3] = [Duration::ZERO, Duration::from_secs(2), Duration::from_secs(10)];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mail {
    SignupCode(String),
    LoginCode(String),
    EmailCode(String),
    ResetCode(String),
    /// Alguém quis usar, num cadastro ou em outra conta, o e-mail de uma conta que já existe.
    AlreadyInUse,
    PasswordChanged,
    LoginChanged,
    /// Para o endereço antigo.
    EmailChanged,
}

/// Quanto vale um código, também dito no e-mail.
pub const CODE_MINUTES: i64 = 10;

impl Mail {
    pub fn subject(&self) -> String {
        match self {
            Self::SignupCode(code) => format!("{code} é o código para criar a sua conta no Call"),
            Self::LoginCode(code) => format!("{code} é o código para entrar no Call"),
            Self::EmailCode(code) => format!("{code} é o código para confirmar o seu e-mail"),
            Self::ResetCode(code) => format!("{code} é o código para trocar a sua senha"),
            Self::AlreadyInUse => "Este e-mail já tem uma conta no Call".to_owned(),
            Self::PasswordChanged => "A senha da sua conta no Call foi trocada".to_owned(),
            Self::LoginChanged => "O login da sua conta no Call foi trocado".to_owned(),
            Self::EmailChanged => "O e-mail da sua conta no Call foi trocado".to_owned(),
        }
    }

    /// Os parágrafos do e-mail, em texto puro.
    fn paragraphs(&self) -> Vec<String> {
        let code = |code: &str, use_it: &str, not_you: &str| {
            vec![
                use_it.to_owned(),
                code.to_owned(),
                format!("O código vale por {CODE_MINUTES} minutos. Não o passe a ninguém."),
                not_you.to_owned(),
            ]
        };
        match self {
            Self::SignupCode(c) => code(
                c,
                "Digite este código no Call para criar a sua conta:",
                "Se você não pediu, ignore este e-mail: nenhuma conta será criada.",
            ),
            Self::LoginCode(c) => code(
                c,
                "Digite este código no Call para entrar na sua conta:",
                "Se não foi você, alguém sabe a sua senha: troque-a no Call, em Esqueci a senha.",
            ),
            Self::EmailCode(c) => code(
                c,
                "Digite este código no Call para confirmar este e-mail na sua conta:",
                "Se você não pediu, ignore este e-mail.",
            ),
            Self::ResetCode(c) => code(
                c,
                "Digite este código no Call para escolher uma senha nova:",
                "Se você não pediu, ignore este e-mail: a sua senha continua a mesma.",
            ),
            Self::AlreadyInUse => vec![
                "Alguém tentou usar este e-mail numa conta do Call, mas ele já é de uma conta."
                    .to_owned(),
                "Se foi você, entre com este e-mail e a sua senha. Se não lembra dela, use \
                 Esqueci a senha na tela de entrada."
                    .to_owned(),
                "Se não foi você, não precisa fazer nada.".to_owned(),
            ],
            Self::PasswordChanged => vec![
                "A senha da sua conta no Call acabou de ser trocada, e os outros aparelhos saíram \
                 da conta."
                    .to_owned(),
                "Se não foi você, troque a senha agora no Call, em Esqueci a senha.".to_owned(),
            ],
            Self::LoginChanged => vec![
                "O login da sua conta no Call acabou de ser trocado. O antigo não entra mais."
                    .to_owned(),
                "Se não foi você, alguém sabe a sua senha: troque-a agora no Call, em Esqueci a \
                 senha, com este e-mail no lugar do login."
                    .to_owned(),
            ],
            Self::EmailChanged => vec![
                "O e-mail da sua conta no Call acabou de ser trocado, e este endereço não vale \
                 mais para entrar."
                    .to_owned(),
                "Se não foi você, fale com quem cuida do servidor do Call.".to_owned(),
            ],
        }
    }

    fn code(&self) -> Option<&str> {
        match self {
            Self::SignupCode(c) | Self::LoginCode(c) | Self::EmailCode(c) | Self::ResetCode(c) => {
                Some(c)
            }
            Self::AlreadyInUse
            | Self::PasswordChanged
            | Self::LoginChanged
            | Self::EmailChanged => None,
        }
    }

    pub fn text(&self) -> String {
        self.paragraphs().join("\n\n")
    }

    /// Sem imagens nem links: nada para rastrear, e nada para um golpe imitar.
    pub fn html(&self) -> String {
        let paragraphs: String = self
            .paragraphs()
            .iter()
            .map(|p| {
                let style = if self.code() == Some(p) {
                    "font-size:32px;font-weight:bold;letter-spacing:6px"
                } else {
                    "font-size:16px;line-height:1.5"
                };
                format!("<p style=\"{style}\">{p}</p>")
            })
            .collect();
        format!(
            "<div style=\"font-family:sans-serif;max-width:480px;margin:0 auto;padding:24px\">\
             {paragraphs}</div>"
        )
    }
}

type Sending = Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>>;

/// Quem leva os e-mails: o Resend, o log em desenvolvimento, ou um de mentira nos testes.
pub trait Mailer: Send + Sync {
    /// `id` é o mesmo nas tentativas do mesmo e-mail, para ele não chegar repetido.
    fn send(&self, id: Uuid, to: &str, mail: &Mail) -> Sending;
}

/// A API do Resend (<https://resend.com/docs/api-reference/emails/send-email>).
pub struct Resend {
    url: String,
    key: String,
    from: String,
    http: reqwest::Client,
}

impl Resend {
    pub fn new(key: String, from: String) -> Self {
        Self { url: RESEND_URL.to_owned(), key, from, http: reqwest::Client::new() }
    }

    /// Outro endereço, para os testes.
    #[must_use]
    pub fn at(mut self, url: String) -> Self {
        self.url = url;
        self
    }
}

impl Mailer for Resend {
    fn send(&self, id: Uuid, to: &str, mail: &Mail) -> Sending {
        let request = self
            .http
            .post(&self.url)
            .bearer_auth(&self.key)
            .header("idempotency-key", id.to_string())
            .timeout(TIMEOUT)
            .json(&json!({
                "from": self.from,
                "to": [to],
                "subject": mail.subject(),
                "text": mail.text(),
                "html": mail.html(),
            }));
        Box::pin(async move {
            let status = request.send().await?.status();
            if !status.is_success() {
                // Sem o corpo: ele pode repetir o endereço.
                bail!("o Resend respondeu {status}");
            }
            Ok(())
        })
    }
}

/// Escreve o e-mail no log em vez de mandar. O `Config` só deixa em desenvolvimento.
pub struct LogMailer;

impl Mailer for LogMailer {
    fn send(&self, _id: Uuid, to: &str, mail: &Mail) -> Sending {
        tracing::info!(to, assunto = mail.subject(), "e-mail (só no log)");
        Box::pin(async { Ok(()) })
    }
}

/// Manda em segundo plano, com novas tentativas: quem pediu não espera o serviço, e a demora não
/// diz se havia para quem mandar.
pub fn deliver(mailer: Arc<dyn Mailer>, to: String, mail: Mail) {
    tokio::spawn(async move {
        let id = Uuid::now_v7();
        for (attempt, wait) in ATTEMPTS.into_iter().enumerate() {
            tokio::time::sleep(wait).await;
            // No log, nunca o endereço nem o código.
            match mailer.send(id, &to, &mail).await {
                Ok(()) => return,
                Err(err) => tracing::warn!(%id, attempt, error = ?err, "e-mail não enviado"),
            }
        }
        tracing::error!(%id, "e-mail desistido depois de todas as tentativas");
    });
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use axum::{Json, Router, http::HeaderMap, http::StatusCode, routing::post};
    use serde_json::Value;

    use super::*;

    #[test]
    fn code_mails_show_the_code_its_life_and_what_to_do_if_it_was_not_you() {
        type Make = fn(String) -> Mail;
        let makes: [Make; 4] =
            [Mail::SignupCode, Mail::LoginCode, Mail::EmailCode, Mail::ResetCode];
        for make in makes {
            let mail = make("012345".to_owned());
            assert!(mail.subject().starts_with("012345 "), "{}", mail.subject());
            assert!(mail.text().contains("\n\n012345\n\n"), "{}", mail.text());
            assert!(mail.text().contains("10 minutos"), "{}", mail.text());
            assert!(mail.text().contains("Se "), "{}", mail.text());
            assert!(mail.html().contains("letter-spacing:6px\">012345</p>"), "{}", mail.html());
            assert_eq!(mail.html().matches("letter-spacing").count(), 1);
        }
        assert!(!Mail::AlreadyInUse.html().contains("letter-spacing"));
    }

    type Seen = Arc<Mutex<Vec<(HeaderMap, Value)>>>;

    /// Um Resend de mentira, que recusa os `refuse` primeiros pedidos.
    async fn fake_resend(refuse: usize) -> (Arc<dyn Mailer>, Seen) {
        let seen = Seen::default();
        let log = seen.clone();
        let app = Router::new().route(
            "/emails",
            post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                let mut log = log.lock().unwrap();
                log.push((headers, body));
                if log.len() <= refuse { StatusCode::BAD_GATEWAY } else { StatusCode::OK }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/emails", listener.local_addr().unwrap());
        tokio::spawn(axum::serve(listener, app).into_future());
        let resend = Resend::new("re_chave".into(), DEFAULT_FROM.into()).at(url);
        (Arc::new(resend), seen)
    }

    #[tokio::test]
    async fn resend_gets_the_key_and_the_mail_and_a_refusal_is_an_error() {
        let (mailer, seen) = fake_resend(1).await;
        let id = Uuid::now_v7();
        let mail = Mail::LoginCode("012345".into());
        let err = mailer.send(id, "ana@exemplo.com", &mail).await.unwrap_err();
        assert_eq!(err.to_string(), "o Resend respondeu 502 Bad Gateway");
        mailer.send(id, "ana@exemplo.com", &mail).await.unwrap();

        let seen = seen.lock().unwrap();
        let (headers, body) = &seen[1];
        assert_eq!(headers["authorization"], "Bearer re_chave");
        assert_eq!(headers["idempotency-key"], id.to_string().as_str());
        assert_eq!(body["from"], DEFAULT_FROM);
        assert_eq!(body["to"], json!(["ana@exemplo.com"]));
        assert_eq!(body["subject"], mail.subject());
        assert_eq!(body["text"], mail.text());
        assert_eq!(body["html"], mail.html());
    }

    #[tokio::test]
    async fn a_failed_delivery_is_tried_again_as_the_same_mail() {
        let (mailer, seen) = fake_resend(1).await;
        deliver(mailer, "ana@exemplo.com".into(), Mail::PasswordChanged);
        let twice = async {
            while seen.lock().unwrap().len() < 2 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(8), twice).await.expect("não tentou de novo");
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].0["idempotency-key"], seen[1].0["idempotency-key"]);
    }
}
