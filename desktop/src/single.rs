//! Um Call só por vez neste computador. Abrir de novo chama a janela do que já está aberto, e o
//! segundo processo termina.
//!
//! Um evento nomeado do Windows faz as duas coisas: existir quer dizer que já há um Call aberto, e
//! sinalizar pede a janela dele. O Windows o apaga quando o processo termina, mesmo num travamento
//! ou quando o instalador fecha o app: nada fica preso.

#[cfg(windows)]
pub use platform::{claim, listen, release};

/// Este é o único Call aberto? Se não for, o outro já foi chamado. Fora do Windows não há trava.
#[cfg(not(windows))]
pub fn claim() -> bool {
    true
}

/// Chama `open` cada vez que alguém abrir o Call de novo.
#[cfg(not(windows))]
pub fn listen(_: impl Fn() + Send + 'static) {}

/// O Call está fechando: quem o abrir de agora em diante abre outro.
#[cfg(not(windows))]
pub fn release() {}

#[cfg(windows)]
#[allow(unsafe_code, reason = "o evento nomeado só existe como Win32")]
mod platform {
    use std::{
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        sync::{Arc, Mutex, PoisonError},
    };

    use windows::{
        Win32::{
            Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0},
            System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
            UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow},
        },
        core::{PCWSTR, Result, w},
    };

    /// `Local\`: um Call por sessão do Windows. Outra pessoa, com a conta dela, abre o dela.
    const NAME: PCWSTR = w!("Local\\app.call.desktop.abrir");

    /// O evento, enquanto este for o Call aberto.
    static CLAIMED: Mutex<Option<Arc<OwnedHandle>>> = Mutex::new(None);

    pub fn claim() -> bool {
        match open(NAME) {
            Ok((event, true)) => {
                *CLAIMED.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(event));
                true
            }
            Ok((other, false)) => {
                // Este processo veio de um clique da pessoa e pode pôr uma janela na frente; o que
                // já estava aberto só pode com esta licença.
                let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
                call(&other);
                false
            }
            // Dois Calls abertos incomodam menos que nenhum.
            Err(err) => {
                log::warn!("instância única: sem a trava ({err})");
                true
            }
        }
    }

    pub fn listen(open: impl Fn() + Send + 'static) {
        let claimed = || CLAIMED.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let Some(event) = claimed() else { return };
        std::thread::spawn(move || {
            while wait(&event) && claimed().is_some() {
                open();
            }
        });
    }

    pub fn release() {
        // Acorda a thread do [`listen`], que solta a última referência ao evento.
        if let Some(event) = CLAIMED.lock().unwrap_or_else(PoisonError::into_inner).take() {
            call(&event);
        }
    }

    /// O evento `name` e se ele nasceu aqui (`false`: outro processo já o tinha).
    fn open(name: PCWSTR) -> Result<(OwnedHandle, bool)> {
        // Volta sozinho a não sinalizado: cada chamada acorda a espera uma vez.
        let event = unsafe { CreateEventW(None, false, false, name) }?;
        let created = unsafe { GetLastError() } != ERROR_ALREADY_EXISTS;
        // SAFETY: o `CreateEventW` acabou de entregar este handle, e ninguém mais o fecha.
        Ok((unsafe { OwnedHandle::from_raw_handle(event.0) }, created))
    }

    fn call(event: &OwnedHandle) {
        if let Err(err) = unsafe { SetEvent(HANDLE(event.as_raw_handle())) } {
            log::warn!("instância única: não chamei a janela ({err})");
        }
    }

    fn wait(event: &OwnedHandle) -> bool {
        let done = unsafe { WaitForSingleObject(HANDLE(event.as_raw_handle()), INFINITE) };
        done == WAIT_OBJECT_0
    }

    #[cfg(test)]
    mod tests {
        use std::{sync::mpsc, time::Duration};

        use super::*;

        #[test]
        fn a_second_call_wakes_the_first_and_does_not_open() {
            assert!(claim(), "ninguém aberto: este abre");
            let (tell, told) = mpsc::channel();
            listen(move || tell.send(()).unwrap());

            assert!(!claim(), "já há um aberto");
            told.recv_timeout(Duration::from_secs(5)).expect("o primeiro é chamado");
            assert!(!claim());
            told.recv_timeout(Duration::from_secs(5)).expect("e de novo na próxima vez");

            release();
            // A thread solta o evento e o `tell` juntos.
            assert_eq!(
                told.recv_timeout(Duration::from_secs(5)),
                Err(mpsc::RecvTimeoutError::Disconnected),
                "fechar não chama a janela"
            );
            let (_, created) = open(NAME).unwrap();
            assert!(created, "fechado, o próximo abre");
        }
    }
}
