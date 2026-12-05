//! O cookie de refresh entre uma abertura do app e outra, no Cofre de Credenciais do Windows.
//! Fora do Windows não há onde guardar, e a sessão dura só enquanto o app está aberto.

/// Uma entrada por API, para a sessão local e a de produção não se misturarem.
#[cfg(windows)]
fn entry(api_url: &str) -> Option<keyring::Entry> {
    keyring::Entry::new("Call", api_url).ok()
}

pub fn load(api_url: &str) -> Option<String> {
    #[cfg(windows)]
    return entry(api_url)?.get_password().ok();
    #[cfg(not(windows))]
    {
        let _ = api_url;
        None
    }
}

/// Como [`load`], mas, sem nada salvo para `api_url`, traz a sessão salva para `old_url`, o endereço
/// anterior da mesma API: ela passa a ficar no endereço novo, e a entrada antiga é apagada. Assim
/// uma troca de endereço não desconecta ninguém.
pub fn load_or_move(api_url: &str, old_url: &str) -> Option<String> {
    move_session(api_url, old_url, load, save)
}

fn move_session(
    api_url: &str,
    old_url: &str,
    load: impl Fn(&str) -> Option<String>,
    mut save: impl FnMut(&str, Option<&str>),
) -> Option<String> {
    if let Some(cookie) = load(api_url) {
        return Some(cookie);
    }
    let cookie = load(old_url)?;
    save(api_url, Some(&cookie));
    save(old_url, None);
    Some(cookie)
}

/// Guarda o cookie, ou apaga a entrada com `None`. Uma falha do cofre só faz a sessão não
/// sobreviver a fechar o app, então é ignorada.
pub fn save(api_url: &str, cookie: Option<&str>) {
    #[cfg(windows)]
    if let Some(entry) = entry(api_url) {
        let _ = match cookie {
            Some(cookie) => entry.set_password(cookie),
            None => entry.delete_credential(),
        };
    }
    #[cfg(not(windows))]
    let _ = (api_url, cookie);
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::HashMap};

    use super::*;

    const NEW: &str = "https://callserver.com.br";
    const OLD: &str = "https://call-70hr.onrender.com";

    /// Roda `move_session` sobre um cofre de mentira e devolve o cookie e o cofre depois.
    fn run(vault: &[(&str, &str)]) -> (Option<String>, HashMap<String, String>) {
        let vault = RefCell::new(
            vault.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<HashMap<_, _>>(),
        );
        let cookie = move_session(
            NEW,
            OLD,
            |url| vault.borrow().get(url).cloned(),
            |url, cookie| {
                let mut vault = vault.borrow_mut();
                match cookie {
                    Some(c) => vault.insert(url.to_owned(), c.to_owned()),
                    None => vault.remove(url),
                };
            },
        );
        (cookie, vault.into_inner())
    }

    #[test]
    fn the_old_address_session_moves_to_the_new_one() {
        let (cookie, vault) = run(&[(OLD, "refresh_token=a")]);
        assert_eq!(cookie.as_deref(), Some("refresh_token=a"));
        assert_eq!(vault.get(NEW).map(String::as_str), Some("refresh_token=a"));
        assert!(!vault.contains_key(OLD), "a entrada antiga sai");
    }

    #[test]
    fn a_session_at_the_new_address_wins_and_the_old_one_stays() {
        let (cookie, vault) = run(&[(NEW, "refresh_token=novo"), (OLD, "refresh_token=velho")]);
        assert_eq!(cookie.as_deref(), Some("refresh_token=novo"));
        assert_eq!(vault.len(), 2, "nada muda no cofre");
    }

    #[test]
    fn without_any_session_nothing_is_written() {
        let (cookie, vault) = run(&[]);
        assert_eq!(cookie, None);
        assert!(vault.is_empty());
    }
}
