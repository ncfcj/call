//! Os códigos mandados por e-mail: criar, mandar de novo e conferir.
//!
//! O banco guarda só o HMAC do código. Cada desafio aceita [`MAX_ATTEMPTS`] tentativas por envio e
//! resolve uma vez só; os limites por conta e por endereço ficam em `limit.rs`.

use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, KeyInit, Mac};
use proto::{
    UserId,
    auth::{CODE_LEN, CODE_RESEND_SECS, RESET_CODE_LEN},
};
use sha2::Sha256;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    limit::Limits,
    mail::{self, CODE_MINUTES, Mail, Mailer},
    state::AppState,
};

/// Tentativas erradas por código enviado.
const MAX_ATTEMPTS: i32 = 5;
/// Até quando dá para pedir outro código do mesmo desafio; depois, a faxina o apaga.
pub const CHALLENGE_MINUTES: i64 = 60;

/// Para que serve o código. Um código só resolve o que foi pedido com ele.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Criar a conta.
    Signup,
    /// Entrar, depois da senha certa.
    Login,
    /// Adicionar ou trocar o e-mail da conta.
    Email,
    /// Trocar a senha esquecida.
    Reset,
}

impl Purpose {
    const ALL: [Self; 4] = [Self::Signup, Self::Login, Self::Email, Self::Reset];

    /// Como fica no banco.
    fn name(self) -> &'static str {
        match self {
            Self::Signup => "signup",
            Self::Login => "login",
            Self::Email => "email",
            Self::Reset => "reset",
        }
    }

    fn from_name(name: &str) -> AppResult<Self> {
        let found = Self::ALL.into_iter().find(|p| p.name() == name);
        found.ok_or_else(|| anyhow::anyhow!("propósito desconhecido no banco: {name}").into())
    }

    /// Qualquer um pede, sem provar nada antes: os limites são mais apertados.
    fn is_anonymous(self) -> bool {
        matches!(self, Self::Signup | Self::Reset)
    }

    fn digits(self) -> usize {
        match self {
            Self::Signup | Self::Login | Self::Email => CODE_LEN,
            Self::Reset => RESET_CODE_LEN,
        }
    }

    fn mail(self, code: String) -> Mail {
        match self {
            Self::Signup => Mail::SignupCode(code),
            Self::Login => Mail::LoginCode(code),
            Self::Email => Mail::EmailCode(code),
            Self::Reset => Mail::ResetCode(code),
        }
    }
}

/// Chave do HMAC dos códigos.
pub struct CodeKey(Hmac<Sha256>);

impl CodeKey {
    /// Usa o segredo do JWT, com um rótulo próprio (como o `refresh::SuccessorKey`).
    pub fn new(secret: &[u8]) -> Self {
        let mut mac =
            Hmac::new_from_slice(secret).expect("o HMAC aceita chave de qualquer tamanho");
        mac.update(b"email-code\0");
        Self(mac)
    }

    /// O desafio entra na conta: o mesmo código em dois desafios tem HMACs diferentes.
    fn mac(&self, challenge: Uuid, code: &str) -> Hmac<Sha256> {
        let mut mac = self.0.clone();
        mac.update(challenge.as_bytes());
        mac.update(code.as_bytes());
        mac
    }

    fn hash(&self, challenge: Uuid, code: &str) -> Vec<u8> {
        self.mac(challenge, code).finalize().into_bytes().to_vec()
    }

    /// Compara em tempo constante. As pessoas colam o código com espaços.
    fn matches(&self, challenge: Uuid, code: &str, hash: &[u8]) -> bool {
        let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        self.mac(challenge, &code).verify_slice(hash).is_ok()
    }
}

fn generate(purpose: Purpose) -> String {
    (0..purpose.digits()).map(|_| char::from(rand::random_range(b'0'..=b'9'))).collect()
}

/// Conta um envio, ou recusa com `429`. `key` é a conta ou, nos pedidos anônimos, o que a pessoa
/// digitou: assim o limite chega na mesma hora, exista a conta ou não.
fn count_send(limits: &Limits, purpose: Purpose, key: &str) -> AppResult<()> {
    if purpose.is_anonymous() {
        limits.code_address.check(key.to_owned())?;
        limits.code_anonymous.check(())
    } else {
        limits.code_account.check(key.to_owned())
    }
}

/// Para quem é o desafio.
#[derive(Debug, Clone, Copy)]
pub enum Target<'a> {
    /// O código vai para este endereço.
    Code(&'a str),
    /// O endereço já é de outra conta: em vez do código, vai um aviso ao dono dele.
    Taken(&'a str),
    /// Não há conta: nada é enviado.
    Nobody,
}

/// O cadastro à espera do código.
#[derive(sqlx::FromRow)]
pub struct PendingSignup {
    pub login: String,
    pub username: String,
    pub display_name: String,
    pub password_hash: String,
}

/// Um pedido de código.
pub struct Request<'a> {
    pub purpose: Purpose,
    pub user: Option<UserId>,
    pub target: Target<'a>,
    /// Quem gasta o limite de envios (ver [`count_send`]).
    pub limit_key: &'a str,
    pub signup: Option<&'a PendingSignup>,
}

/// Cria um desafio e manda o e-mail dele.
pub async fn start(
    state: &AppState,
    mailer: &Arc<dyn Mailer>,
    request: Request<'_>,
) -> AppResult<Uuid> {
    let Request { purpose, user, target, limit_key, signup } = request;
    count_send(&state.limits, purpose, limit_key)?;
    let id = Uuid::now_v7();
    let (email, code) = match target {
        Target::Code(email) => (Some(email), Some(generate(purpose))),
        Target::Taken(email) => (Some(email), None),
        Target::Nobody => (None, None),
    };
    let mut tx = state.db.begin().await?;
    sqlx::query(
        "INSERT INTO email_codes (id, purpose, user_id, email, limit_key, code_hash, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(purpose.name())
    .bind(user.map(|user| user.0))
    .bind(email)
    .bind(limit_key)
    .bind(code.as_deref().map(|code| state.code_key.hash(id, code)))
    .bind(Utc::now() + Duration::minutes(CODE_MINUTES))
    .execute(&mut *tx)
    .await?;
    if let Some(signup) = signup {
        sqlx::query(
            "INSERT INTO pending_signups (code_id, login, username, display_name, password_hash)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(&signup.login)
        .bind(&signup.username)
        .bind(&signup.display_name)
        .bind(&signup.password_hash)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    send(mailer, purpose, email, code);
    Ok(id)
}

fn send(mailer: &Arc<dyn Mailer>, purpose: Purpose, email: Option<&str>, code: Option<String>) {
    if let Some(email) = email {
        let mail = code.map_or(Mail::AlreadyInUse, |code| purpose.mail(code));
        mail::deliver(mailer.clone(), email.to_owned(), mail);
    }
}

#[derive(sqlx::FromRow)]
struct ResendRow {
    purpose: String,
    email: Option<String>,
    limit_key: String,
    has_code: bool,
    sent_at: DateTime<Utc>,
}

/// Quantos segundos faltam para poder mandar outro código, com o último mandado há `since`.
fn resend_wait(since: Duration) -> Option<u128> {
    let wait = CODE_RESEND_SECS.cast_signed() - since.num_seconds();
    (wait > 0).then(|| wait.unsigned_abs().into())
}

/// Manda outro código para o mesmo desafio; o anterior deixa de valer.
pub async fn resend(state: &AppState, mailer: &Arc<dyn Mailer>, id: Uuid) -> AppResult<()> {
    let mut tx = state.db.begin().await?;
    // A linha fica trancada: dois pedidos juntos não mandam dois e-mails.
    let row: Option<ResendRow> = sqlx::query_as(
        "SELECT purpose, email, limit_key, code_hash IS NOT NULL AS has_code, sent_at
         FROM email_codes WHERE id = $1 AND created_at > $2 FOR UPDATE",
    )
    .bind(id)
    .bind(Utc::now() - Duration::minutes(CHALLENGE_MINUTES))
    .fetch_optional(&mut *tx)
    .await?;
    let row = row.ok_or(AppError::InvalidCode)?;
    if let Some(retry_after) = resend_wait(Utc::now() - row.sent_at) {
        return Err(AppError::RateLimited { retry_after });
    }
    let purpose = Purpose::from_name(&row.purpose)?;
    count_send(&state.limits, purpose, &row.limit_key)?;
    let code = row.has_code.then(|| generate(purpose));
    sqlx::query(
        "UPDATE email_codes SET code_hash = $2, attempts = 0, sent_at = now(), expires_at = $3
         WHERE id = $1",
    )
    .bind(id)
    .bind(code.as_deref().map(|code| state.code_key.hash(id, code)))
    .bind(Utc::now() + Duration::minutes(CODE_MINUTES))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    send(mailer, purpose, row.email.as_deref(), code);
    Ok(())
}

/// Um desafio com o código certo, ainda por gastar (ver [`consume`]).
#[derive(Debug)]
pub struct Checked {
    pub id: Uuid,
    pub purpose: Purpose,
    pub user: Option<UserId>,
    pub email: String,
}

#[derive(sqlx::FromRow)]
struct CodeRow {
    purpose: String,
    user_id: Option<Uuid>,
    email: Option<String>,
    code_hash: Option<Vec<u8>>,
}

/// Confere o código de um desafio de um dos `purposes`. Errado, vencido, gasto, de fachada e
/// inexistente dão o mesmo erro.
pub async fn check(
    state: &AppState,
    purposes: &[Purpose],
    id: Uuid,
    code: &str,
) -> AppResult<Checked> {
    let names: Vec<&str> = purposes.iter().map(|p| p.name()).collect();
    // A tentativa conta antes de comparar: muitos pedidos juntos não passam do limite.
    let row: Option<CodeRow> = sqlx::query_as(
        "UPDATE email_codes SET attempts = attempts + 1
         WHERE id = $1 AND purpose = ANY($2) AND expires_at > now() AND attempts < $3
         RETURNING purpose, user_id, email, code_hash",
    )
    .bind(id)
    .bind(names)
    .bind(MAX_ATTEMPTS)
    .fetch_optional(&state.db)
    .await?;
    match row {
        Some(CodeRow { purpose, user_id, email: Some(email), code_hash: Some(hash) })
            if state.code_key.matches(id, code, &hash) =>
        {
            let purpose = Purpose::from_name(&purpose)?;
            Ok(Checked { id, purpose, user: user_id.map(UserId), email })
        }
        _ => Err(AppError::InvalidCode),
    }
}

/// Gasta o desafio, na transação do que ele autoriza. Quem chega depois recebe o erro de código.
pub async fn consume(tx: &mut Transaction<'_, Postgres>, id: Uuid) -> AppResult<()> {
    let deleted = sqlx::query("DELETE FROM email_codes WHERE id = $1").bind(id).execute(&mut **tx);
    match deleted.await?.rows_affected() {
        0 => Err(AppError::InvalidCode),
        _ => Ok(()),
    }
}

/// Apaga os desafios da conta: a senha ou o e-mail mudou, e nada do que foi pedido antes vale.
pub async fn forget_all(tx: &mut Transaction<'_, Postgres>, user: UserId) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM email_codes WHERE user_id = $1")
        .bind(user.0)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_digits_and_the_reset_one_is_longer() {
        for (purpose, digits) in
            [(Purpose::Signup, 6), (Purpose::Login, 6), (Purpose::Email, 6), (Purpose::Reset, 8)]
        {
            let codes: Vec<String> = (0..50).map(|_| generate(purpose)).collect();
            assert!(codes.iter().all(|c| c.len() == digits), "{purpose:?}");
            assert!(codes.iter().all(|c| c.bytes().all(|b| b.is_ascii_digit())), "{codes:?}");
            assert!(codes.iter().any(|c| c != &codes[0]), "sorteados");
        }
    }

    #[test]
    fn purposes_survive_the_database_and_an_unknown_one_is_an_internal_error() {
        for purpose in Purpose::ALL {
            assert_eq!(Purpose::from_name(purpose.name()).unwrap(), purpose);
        }
        assert!(matches!(Purpose::from_name("outro"), Err(AppError::Internal(_))));
    }

    #[test]
    fn another_code_waits_a_whole_minute() {
        let waits = [0, 1, 59, 60, 61].map(|secs| resend_wait(Duration::seconds(secs)));
        assert_eq!(waits, [Some(60), Some(59), Some(1), None, None]);
    }

    #[test]
    fn a_code_only_matches_its_own_challenge_and_secret() {
        let key = CodeKey::new(b"segredo");
        let (id, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let hash = key.hash(id, "012345");
        assert_eq!(hash.len(), 32);
        assert!(key.matches(id, "012345", &hash));
        assert!(key.matches(id, " 012 345\n", &hash), "colado com espaços");
        assert!(!key.matches(id, "012346", &hash));
        assert!(!key.matches(id, "", &hash));
        assert!(!key.matches(other, "012345", &hash));
        assert!(!CodeKey::new(b"outro").matches(id, "012345", &hash));
    }
}
