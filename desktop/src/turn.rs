//! A vez de transmitir a tela: qual das capturas é a que está no ar.

use std::sync::{Arc, Mutex, PoisonError};

/// A vez de uma tela no ar. A tela nova toma a da antiga, que para sozinha: duas mandando pela mesma
/// faixa misturariam os quadros. Largar a vez tira a tela da sala, se ninguém a tomou.
pub struct Turn {
    latest: Arc<Mutex<u64>>,
    number: u64,
    end: Box<dyn Fn() + Send>,
}

impl Turn {
    /// Toma a vez e publica (`publish`) sem que a tela antiga, parando ao mesmo tempo, tire a nova
    /// do ar.
    pub fn take<T>(
        latest: &Arc<Mutex<u64>>,
        end: impl Fn() + Send + 'static,
        publish: impl FnOnce() -> T,
    ) -> (T, Self) {
        let mut number = latest.lock().unwrap_or_else(PoisonError::into_inner);
        *number += 1;
        let turn = Self { latest: latest.clone(), number: *number, end: Box::new(end) };
        (publish(), turn)
    }

    /// Esta tela ainda é a última.
    pub fn mine(&self) -> bool {
        *self.latest.lock().unwrap_or_else(PoisonError::into_inner) == self.number
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let latest = self.latest.lock().unwrap_or_else(PoisonError::into_inner);
        if *latest == self.number {
            (self.end)();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    /// Trocar de tela: a antiga para sozinha e não tira a nova do ar; só a última tira.
    #[test]
    fn a_new_screen_takes_the_turn_and_only_the_last_one_leaves_the_air() {
        let latest = Arc::default();
        let ended = Arc::new(AtomicU64::new(0));
        let take = || {
            let ended = ended.clone();
            let end = move || {
                ended.fetch_add(1, Ordering::Relaxed);
            };
            Turn::take(&latest, end, || ()).1
        };
        let old = take();
        assert!(old.mine());
        let new = take();
        assert!(!old.mine() && new.mine());
        drop(old);
        assert_eq!(ended.load(Ordering::Relaxed), 0, "a nova continua no ar");
        drop(new);
        assert_eq!(ended.load(Ordering::Relaxed), 1);
    }
}
