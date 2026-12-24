use std::{sync::LazyLock, time::Duration};

use anyhow::{Context, anyhow};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use tokio::sync::Semaphore;

use crate::error::{AppError, AppResult};

/// Quantos Argon2 rodam ao mesmo tempo. Cada um ocupa 19 MiB, e o contêiner tem um teto de memória.
static SLOTS: Semaphore = Semaphore::const_new(4);

/// Quanto um pedido espera por uma vaga antes de ser recusado.
const SLOT_WAIT: Duration = Duration::from_secs(2);

/// Hash de uma senha qualquer, usado quando o usuário não existe. Assim o login demora o mesmo
/// tempo com ou sem usuário, e o tempo de resposta não revela quais usernames existem.
static DUMMY_HASH: LazyLock<String> = LazyLock::new(|| {
    Argon2::default()
        .hash_password(b"senha-que-ninguem-usa")
        .expect("hash da senha fictícia")
        .to_string()
});

/// Roda o Argon2 fora do runtime async, porque ele ocupa a CPU de propósito, e só com uma vaga.
/// Sem vaga a tempo, devolve `429`.
async fn run<T: Send + 'static>(
    slots: &'static Semaphore,
    job: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> AppResult<T> {
    let busy = AppError::RateLimited { retry_after: SLOT_WAIT.as_secs().into() };
    let Ok(slot) = tokio::time::timeout(SLOT_WAIT, slots.acquire()).await else {
        return Err(busy);
    };
    let slot = slot.context("vagas do Argon2")?;
    let result = tokio::task::spawn_blocking(move || {
        // A vaga vai junto: se quem pediu desistir, a conta continua, e a vaga também.
        let _slot = slot;
        job()
    });
    Ok(result.await.context("tarefa do Argon2")??)
}

/// Gera o hash PHC (`$argon2id$...`) com salt aleatório.
pub async fn hash(password: String) -> AppResult<String> {
    run(&SLOTS, move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|h| h.to_string())
            .map_err(|e| anyhow!("argon2: {e}"))
    })
    .await
}

/// Confere a senha. Com `stored = None` (usuário inexistente), compara com o hash fictício
/// e devolve `false`.
pub async fn verify(password: String, stored: Option<String>) -> AppResult<bool> {
    run(&SLOTS, move || {
        let exists = stored.is_some();
        let stored = stored.unwrap_or_else(|| DUMMY_HASH.clone());
        let parsed = PasswordHash::new(&stored).map_err(|e| anyhow!("hash inválido: {e}"))?;
        let ok = Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok();
        Ok(exists && ok)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hash_then_verify() {
        let h = hash("correta123".into()).await.unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify("correta123".into(), Some(h.clone())).await.unwrap());
        assert!(!verify("errada123".into(), Some(h)).await.unwrap());
    }

    #[tokio::test]
    async fn missing_user_never_verifies() {
        assert!(!verify("senha-que-ninguem-usa".into(), None).await.unwrap());
    }

    #[tokio::test]
    async fn a_job_keeps_its_slot_when_the_caller_gives_up_and_others_are_refused() {
        static ONE: Semaphore = Semaphore::const_new(1);
        let (finish, wait) = std::sync::mpsc::channel::<()>();
        let (started, running) = tokio::sync::oneshot::channel();
        let caller = tokio::spawn(run(&ONE, move || {
            let _ = started.send(());
            Ok(wait.recv()?)
        }));
        running.await.unwrap();
        caller.abort();
        assert!(caller.await.unwrap_err().is_cancelled());

        let refused = run(&ONE, || Ok(())).await;
        assert!(matches!(refused, Err(AppError::RateLimited { retry_after: 2 })), "{refused:?}");

        finish.send(()).unwrap();
        run(&ONE, || Ok(())).await.expect("a conta acabou e devolveu a vaga");
    }
}
