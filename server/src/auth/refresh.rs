//! Refresh tokens rotativos com detecção de reuso.
//!
//! O token é um valor aleatório de 256 bits; o banco guarda só o SHA-256 dele, então um
//! vazamento do banco não entrega sessões válidas.
//!
//! A resposta com o token novo pode se perder no caminho (rede do celular, app fechado antes de
//! gravar o cookie), e aí o dono volta com o token velho sem ter culpa. Por isso, enquanto o
//! sucessor **nunca foi usado**, o token velho ainda vale:
//!
//! - logo depois do uso, devolve o mesmo sucessor (o pedido repetido, ou duas abas juntas);
//! - mais tarde, revoga o sucessor perdido e emite outro.
//!
//! O roubo continua aparecendo: se o velho estava com um ladrão, o sucessor do dono foi revogado,
//! e apresentar um token revogado derruba a família inteira, com o ladrão junto.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, KeyInit, Mac};
use proto::{Session, UserId};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::error::{AppError, AppResult};

/// Quanto uma sessão pode ficar parada: cada uso renova o prazo, e não há limite absoluto.
pub const REFRESH_TTL_DAYS: i64 = 365;

/// Janela em que reapresentar um token recém-usado devolve o mesmo sucessor, em vez de outro.
/// Cobre o pedido repetido e duas abas pedindo refresh ao mesmo tempo com o mesmo cookie.
const REUSE_GRACE_SECS: i64 = 120;

/// Chave que calcula o sucessor de um token. Assim o servidor repete a mesma resposta sem guardar
/// o token em claro em lugar nenhum.
pub struct SuccessorKey(Hmac<Sha256>);

impl SuccessorKey {
    /// Usa o segredo do JWT. O rótulo com `\0` separa os dois usos: a entrada assinada de um JWT
    /// só tem base64url e pontos.
    pub fn new(secret: &[u8]) -> Self {
        let mut mac =
            Hmac::new_from_slice(secret).expect("o HMAC aceita chave de qualquer tamanho");
        mac.update(b"refresh-successor\0");
        Self(mac)
    }

    /// O sucessor do token usado em `used_at`. Um uso novo do mesmo token dá outro sucessor.
    fn successor(&self, token: &str, used_at: DateTime<Utc>) -> String {
        let mut mac = self.0.clone();
        mac.update(&used_at.timestamp_micros().to_be_bytes());
        mac.update(token.as_bytes());
        URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
    }
}

fn hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn generate() -> String {
    let bytes: [u8; 32] = rand::random();
    URL_SAFE_NO_PAD.encode(bytes)
}

async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    user: UserId,
    family: Uuid,
    token: &str,
    device: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, family_id, token_hash, expires_at, device)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(user.0)
    .bind(family)
    .bind(hash(token))
    .bind(Utc::now() + Duration::days(REFRESH_TTL_DAYS))
    .bind(device)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Um refresh token novo e a sessão (família) dele.
pub struct Issued {
    pub session: Uuid,
    pub token: String,
}

/// O resultado de apresentar um refresh token que existe.
pub enum Rotation {
    Next(UserId, Issued),
    /// Era um token já trocado, sinal de roubo: a sessão inteira acabou.
    Revoked(Uuid),
}

/// Abre uma família nova (login ou cadastro) no aparelho `device` e devolve o primeiro token.
pub async fn start_session(db: &PgPool, user: UserId, device: Option<&str>) -> AppResult<Issued> {
    let mut tx = db.begin().await?;
    let token = generate();
    let session = Uuid::now_v7();
    insert(&mut tx, user, session, &token, device).await?;
    tx.commit().await?;
    Ok(Issued { session, token })
}

/// O que fazer com um refresh token apresentado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// Válido: marca como usado e emite o próximo.
    Rotate,
    /// Usado agora há pouco, e o sucessor ainda não: devolve o mesmo sucessor.
    Repeat,
    /// Usado há mais tempo, e o sucessor nunca foi: a resposta se perdeu. Troca o sucessor.
    Replace,
    /// Vencido, ou velho mas ainda dentro da janela: só recusa.
    Reject,
    /// Velho e fora da janela, ou revogado: sinal de roubo; revoga a família inteira.
    RevokeFamily,
}

#[derive(sqlx::FromRow)]
struct TokenRow {
    id: Uuid,
    user_id: Uuid,
    expires_at: DateTime<Utc>,
    used_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
    device: Option<String>,
    /// Outro token da família foi usado depois deste: o sucessor chegou ao dono.
    overtaken: bool,
}

fn classify(row: &TokenRow, now: DateTime<Utc>) -> Verdict {
    if row.expires_at <= now {
        return Verdict::Reject;
    }
    if row.revoked_at.is_some() {
        return Verdict::RevokeFamily;
    }
    let Some(used_at) = row.used_at else { return Verdict::Rotate };
    let recent = now - used_at <= Duration::seconds(REUSE_GRACE_SECS);
    match (row.overtaken, recent) {
        (false, true) => Verdict::Repeat,
        (false, false) => Verdict::Replace,
        (true, true) => Verdict::Reject,
        (true, false) => Verdict::RevokeFamily,
    }
}

/// Acha a família do token e a tranca até o fim da transação: dois tokens da mesma família não
/// podem ser trocados ao mesmo tempo, ou um não veria o uso do outro.
async fn lock_family(
    tx: &mut Transaction<'_, Postgres>,
    token_hash: &[u8],
) -> sqlx::Result<Option<Uuid>> {
    let family: Option<Uuid> =
        sqlx::query_scalar("SELECT family_id FROM refresh_tokens WHERE token_hash = $1")
            .bind(token_hash)
            .fetch_optional(&mut **tx)
            .await?;
    if let Some(family) = family {
        lock(tx, family).await?;
    }
    Ok(family)
}

async fn lock(tx: &mut Transaction<'_, Postgres>, family: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0))")
        .bind(family)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Troca um refresh token válido por outro da mesma família.
///
/// Reapresentar um token velho cujo sucessor já foi usado (fora da janela de tolerância) revoga a
/// família inteira: ou o ladrão ou o dono legítimo está com ele, e não dá para saber qual.
///
/// `device` atualiza o nome do aparelho; sem ele, fica o de antes.
pub async fn rotate(
    db: &PgPool,
    key: &SuccessorKey,
    token: &str,
    device: Option<&str>,
) -> AppResult<Rotation> {
    let token_hash = hash(token);
    let mut tx = db.begin().await?;
    let family = lock_family(&mut tx, &token_hash).await?.ok_or(AppError::Unauthorized)?;

    // Lido só depois da tranca, para ver o que outro pedido acabou de mudar.
    let row: TokenRow = sqlx::query_as(
        "SELECT id, user_id, expires_at, used_at, revoked_at, device,
                EXISTS (SELECT 1 FROM refresh_tokens later
                        WHERE later.family_id = t.family_id AND later.used_at > t.used_at)
                    AS overtaken
         FROM refresh_tokens t WHERE token_hash = $1",
    )
    .bind(&token_hash)
    .fetch_one(&mut *tx)
    .await?;
    let user = UserId(row.user_id);

    match classify(&row, Utc::now()) {
        Verdict::Rotate => {}
        Verdict::Repeat => {
            let used_at = row.used_at.ok_or(AppError::Unauthorized)?;
            let next = key.successor(token, used_at);
            // Só não existe se foi emitido antes de o sucessor ser calculado (ou com outro
            // segredo): recusa, e passada a janela o `Replace` resolve.
            let issued: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM refresh_tokens WHERE token_hash = $1)",
            )
            .bind(hash(&next))
            .fetch_one(&mut *tx)
            .await?;
            return if issued {
                Ok(Rotation::Next(user, Issued { session: family, token: next }))
            } else {
                Err(AppError::Unauthorized)
            };
        }
        Verdict::Replace => {
            sqlx::query(
                "UPDATE refresh_tokens SET revoked_at = now()
                 WHERE family_id = $1 AND used_at IS NULL AND revoked_at IS NULL",
            )
            .bind(family)
            .execute(&mut *tx)
            .await?;
        }
        Verdict::Reject => return Err(AppError::Unauthorized),
        Verdict::RevokeFamily => {
            tracing::warn!(user = %row.user_id, %family, "refresh token reusado: revogando a família");
            revoke_family(&mut tx, family).await?;
            tx.commit().await?;
            return Ok(Rotation::Revoked(family));
        }
    }

    // `clock_timestamp`, e não `now`: o `now` é o começo da transação, antes da tranca, e a ordem
    // dos usos sairia errada.
    let used_at: DateTime<Utc> = sqlx::query_scalar(
        "UPDATE refresh_tokens SET used_at = clock_timestamp() WHERE id = $1 RETURNING used_at",
    )
    .bind(row.id)
    .fetch_one(&mut *tx)
    .await?;
    let next = key.successor(token, used_at);
    insert(&mut tx, user, family, &next, device.or(row.device.as_deref())).await?;
    tx.commit().await?;
    Ok(Rotation::Next(user, Issued { session: family, token: next }))
}

/// Logout: revoga a família do token apresentado e a devolve. Token desconhecido não é erro.
pub async fn end_session(db: &PgPool, token: &str) -> AppResult<Option<Uuid>> {
    let mut tx = db.begin().await?;
    let family = lock_family(&mut tx, &hash(token)).await?;
    if let Some(family) = family {
        revoke_family(&mut tx, family).await?;
    }
    tx.commit().await?;
    Ok(family)
}

#[derive(sqlx::FromRow)]
struct SessionRow {
    id: Uuid,
    device: Option<String>,
    last_used_at: DateTime<Utc>,
}

/// As sessões abertas da conta, da usada há menos tempo para a mais antiga. `current` é a de quem
/// pergunta.
pub async fn sessions(db: &PgPool, user: UserId, current: Option<Uuid>) -> AppResult<Vec<Session>> {
    // Cada renovação cria um token: o último criado diz quando e em que aparelho foi o último uso.
    let rows: Vec<SessionRow> = sqlx::query_as(
        "SELECT family_id AS id, device, created_at AS last_used_at FROM (
             SELECT DISTINCT ON (family_id) family_id, device, created_at, revoked_at, expires_at
             FROM refresh_tokens WHERE user_id = $1
             ORDER BY family_id, id DESC
         ) last
         WHERE revoked_at IS NULL AND expires_at > now()
         ORDER BY created_at DESC",
    )
    .bind(user.0)
    .fetch_all(db)
    .await?;
    let open = |SessionRow { id, device, last_used_at }| Session {
        id,
        device,
        last_used_at,
        current: Some(id) == current,
    };
    let mut sessions: Vec<Session> = rows.into_iter().map(open).collect();
    // A de quem pergunta vem primeiro.
    sessions.sort_by_key(|session| !session.current);
    Ok(sessions)
}

/// Quais sessões abertas da conta encerrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    All,
    /// Todas, menos esta.
    Others(Uuid),
    /// Só esta.
    One(Uuid),
}

/// Encerra as sessões da conta e devolve quais eram.
pub async fn end(
    tx: &mut Transaction<'_, Postgres>,
    user: UserId,
    which: Ending,
) -> sqlx::Result<Vec<Uuid>> {
    // Em ordem, para duas chamadas juntas não se travarem.
    let mut ended: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT family_id FROM refresh_tokens
         WHERE user_id = $1 AND revoked_at IS NULL ORDER BY family_id",
    )
    .bind(user.0)
    .fetch_all(&mut **tx)
    .await?;
    ended.retain(|session| match which {
        Ending::All => true,
        Ending::Others(keep) => *session != keep,
        Ending::One(one) => *session == one,
    });
    for session in &ended {
        // Espera a renovação em andamento, ou o token novo dela escaparia.
        lock(tx, *session).await?;
        revoke_family(tx, *session).await?;
    }
    Ok(ended)
}

/// Se a sessão ainda não foi encerrada.
pub async fn is_active(db: &PgPool, session: Uuid) -> AppResult<bool> {
    let active = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM refresh_tokens
                        WHERE family_id = $1 AND revoked_at IS NULL)",
    )
    .bind(session)
    .fetch_one(db)
    .await?;
    Ok(active)
}

async fn revoke_family(tx: &mut Transaction<'_, Postgres>, family: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = now() WHERE family_id = $1 AND revoked_at IS NULL",
    )
    .bind(family)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + secs, 0).unwrap()
    }

    #[test]
    fn token_is_256_random_bits_and_only_its_hash_is_kept() {
        let token = generate();
        assert_eq!(token.len(), 43, "32 bytes em base64url sem padding");
        assert!(token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        assert_eq!(hash(&token).len(), 32, "SHA-256");
        assert_ne!(token, generate());
    }

    #[test]
    fn hash_is_sha256_of_the_token() {
        // SHA-256 de "abc", vetor de teste do NIST.
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let hex: String = hash("abc").iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, expected);
    }

    #[test]
    fn successor_depends_on_the_secret_the_token_and_the_moment() {
        let key = SuccessorKey::new(b"segredo");
        let next = key.successor("abc", at(0));
        assert_eq!(next.len(), 43, "32 bytes em base64url sem padding");
        assert_eq!(next, key.successor("abc", at(0)), "o pedido repetido recebe o mesmo");
        assert_ne!(next, key.successor("abd", at(0)));
        assert_ne!(next, key.successor("abc", at(0) + Duration::microseconds(1)));
        assert_ne!(next, SuccessorKey::new(b"outro").successor("abc", at(0)));
    }

    /// Um token que vence em 100 s, visto no instante 0.
    fn verdict(used: Option<i64>, overtaken: bool) -> Verdict {
        classify(&row(100, used, None, overtaken), at(0))
    }

    fn row(expires: i64, used: Option<i64>, revoked: Option<i64>, overtaken: bool) -> TokenRow {
        TokenRow {
            id: Uuid::nil(),
            user_id: Uuid::nil(),
            expires_at: at(expires),
            used_at: used.map(at),
            revoked_at: revoked.map(at),
            device: None,
            overtaken,
        }
    }

    #[test]
    fn fresh_token_rotates() {
        assert_eq!(verdict(None, false), Verdict::Rotate);
    }

    #[test]
    fn expired_token_is_rejected() {
        for expires in [0, -1] {
            assert_eq!(classify(&row(expires, None, None, false), at(0)), Verdict::Reject);
            assert_eq!(classify(&row(expires, Some(-5), None, false), at(0)), Verdict::Reject);
        }
    }

    #[test]
    fn revoked_token_revokes_the_family() {
        assert_eq!(classify(&row(100, None, Some(-5), false), at(0)), Verdict::RevokeFamily);
        assert_eq!(classify(&row(100, Some(-6), Some(-5), false), at(0)), Verdict::RevokeFamily);
    }

    #[test]
    fn lost_answer_is_repeated_and_later_replaced() {
        assert_eq!(verdict(Some(-1), false), Verdict::Repeat);
        assert_eq!(verdict(Some(-120), false), Verdict::Repeat, "2 min ainda é a mesma resposta");
        assert_eq!(verdict(Some(-121), false), Verdict::Replace);
        assert_eq!(verdict(Some(-86_400), false), Verdict::Replace);
    }

    #[test]
    fn old_token_with_a_used_successor_is_reuse() {
        assert_eq!(verdict(Some(-1), true), Verdict::Reject);
        assert_eq!(verdict(Some(-120), true), Verdict::Reject);
        assert_eq!(verdict(Some(-121), true), Verdict::RevokeFamily);
    }
}
