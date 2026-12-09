//! Diagnóstico do "ducking" do Windows (issue 14 de `.scratch/desktop-ajustes/`): quando o
//! Windows abaixa os outros sons por "atividade de comunicação", conta no log qual sessão de áudio
//! disparou e quais sessões estavam abertas, de que processo e em que dispositivo.
//!
//! Só observa: registra um `IAudioVolumeDuckNotification` (o mesmo aviso que um player recebe
//! para abaixar o próprio som) e não muda nada no áudio. As linhas saem com "Ducking:" no
//! `log.txt`.

#[cfg(windows)]
pub fn start() {
    let spawned = std::thread::Builder::new().name("ducking".into()).spawn(|| {
        if let Err(e) = imp::run() {
            log::warn!("Ducking: o monitor não abriu: {e}");
        }
    });
    if let Err(e) = spawned {
        log::warn!("Ducking: o monitor não abriu: {e}");
    }
}

#[cfg(not(windows))]
pub fn start() {}

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "as sessões de áudio e o aviso de ducking só existem como COM do WASAPI"
)]
mod imp {
    use std::sync::mpsc;

    use windows::{
        Win32::{
            Media::Audio::{
                AudioSessionState, AudioSessionStateActive, AudioSessionStateExpired,
                AudioSessionStateInactive, DEVICE_STATE_ACTIVE, EDataFlow, ERole,
                IAudioSessionControl2, IAudioSessionManager2, IAudioVolumeDuckNotification,
                IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eAll, eCapture,
                eCommunications, eConsole, eRender,
            },
            System::Com::{
                CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            },
        },
        core::{Interface, PCWSTR, PWSTR},
    };

    /// O que o aviso do Windows manda para a thread do monitor, que é quem lê as sessões.
    pub enum Event {
        Duck { session: String, communication_sessions: u32 },
        Unduck { session: String },
    }

    pub fn run() -> windows::core::Result<()> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };

        let var = |name| std::env::var(name).unwrap_or_else(|_| "-".to_owned());
        log::info!(
            "Ducking: monitor ligado (Call {}, pid {}, CALL_TESTE_ADM {}, CALL_TESTE_CATEGORIA {}). \
             Saída padrão {}, saída de comunicação {}, microfone padrão {}, microfone de \
             comunicação {}",
            env!("CARGO_PKG_VERSION"),
            std::process::id(),
            var("CALL_TESTE_ADM"),
            var("CALL_TESTE_CATEGORIA"),
            default_id(&enumerator, eRender, eConsole),
            default_id(&enumerator, eRender, eCommunications),
            default_id(&enumerator, eCapture, eConsole),
            default_id(&enumerator, eCapture, eCommunications),
        );

        let (tx, rx) = mpsc::channel();
        let notification: IAudioVolumeDuckNotification = notify::Notify(tx).into();
        // O aviso chega por qualquer gerenciador de sessões; o da saída padrão é o do jogo e da
        // música. Os dois precisam ficar vivos para o aviso continuar chegando.
        let mut managers = Vec::new();
        for role in [eConsole, eCommunications] {
            let manager = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, role) }.and_then(
                |device| unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) },
            );
            match manager {
                Ok(manager) => {
                    // Com o id nulo, chegam os avisos de todas as sessões de comunicação.
                    match unsafe { manager.RegisterDuckNotification(PCWSTR::null(), &notification) }
                    {
                        Ok(()) => {
                            managers.push(manager);
                            break;
                        }
                        Err(e) => log::warn!("Ducking: RegisterDuckNotification falhou: {e}"),
                    }
                }
                Err(e) => log::warn!("Ducking: sem o gerenciador de sessões: {e}"),
            }
        }
        if managers.is_empty() {
            return Ok(());
        }

        for event in rx {
            match event {
                Event::Duck { session, communication_sessions } => {
                    log::warn!(
                        "Ducking: o Windows abaixou os outros sons. Sessão de comunicação: \
                         {session} ({communication_sessions} aberta(s)). Sessões agora:"
                    );
                    dump_sessions(&enumerator);
                }
                Event::Unduck { session } => {
                    log::warn!(
                        "Ducking: o Windows devolveu o volume. Sessão que fechou: {session}"
                    );
                }
            }
        }
        Ok(())
    }

    fn default_id(enumerator: &IMMDeviceEnumerator, flow: EDataFlow, role: ERole) -> String {
        match unsafe { enumerator.GetDefaultAudioEndpoint(flow, role) } {
            Ok(device) => device_id(&device),
            Err(e) => format!("(nenhum: {e})"),
        }
    }

    fn device_id(device: &IMMDevice) -> String {
        unsafe { device.GetId() }.map_or_else(|e| format!("(sem id: {e})"), take)
    }

    /// Lê e libera uma string que o COM alocou.
    fn take(text: PWSTR) -> String {
        if text.is_null() {
            return String::new();
        }
        let out = unsafe { text.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(text.as_ptr().cast())) };
        out
    }

    fn state_name(state: AudioSessionState) -> &'static str {
        if state == AudioSessionStateActive {
            "tocando"
        } else if state == AudioSessionStateInactive {
            "aberta, parada"
        } else if state == AudioSessionStateExpired {
            "fechada"
        } else {
            "?"
        }
    }

    /// Todas as sessões de todos os dispositivos ativos (saídas e microfones), uma por linha.
    fn dump_sessions(enumerator: &IMMDeviceEnumerator) {
        let me = std::process::id();
        let devices = match unsafe { enumerator.EnumAudioEndpoints(eAll, DEVICE_STATE_ACTIVE) } {
            Ok(devices) => devices,
            Err(e) => {
                log::warn!("Ducking:   sem a lista de dispositivos: {e}");
                return;
            }
        };
        let count = unsafe { devices.GetCount() }.unwrap_or(0);
        for i in 0..count {
            let Ok(device) = (unsafe { devices.Item(i) }) else { continue };
            let id = device_id(&device);
            let Ok(manager) =
                (unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) })
            else {
                continue;
            };
            let Ok(sessions) = (unsafe { manager.GetSessionEnumerator() }) else { continue };
            let total = unsafe { sessions.GetCount() }.unwrap_or(0);
            for j in 0..total {
                let Ok(session) = (unsafe { sessions.GetSession(j) }) else { continue };
                let Ok(session) = session.cast::<IAudioSessionControl2>() else { continue };
                let pid = unsafe { session.GetProcessId() }.unwrap_or(0);
                let state = unsafe { session.GetState() }.map_or("?", state_name);
                if state == "fechada" {
                    continue;
                }
                let instance =
                    unsafe { session.GetSessionInstanceIdentifier() }.map(take).unwrap_or_default();
                let mine = if pid == me { " [Call]" } else { "" };
                log::warn!("Ducking:   {id}: pid {pid}{mine}, {state}, {instance}");
            }
        }
    }

    mod notify {
        use std::sync::mpsc::Sender;

        use windows::{
            Win32::Media::Audio::{
                IAudioVolumeDuckNotification, IAudioVolumeDuckNotification_Impl,
            },
            core::PCWSTR,
        };

        use super::Event;

        #[windows::core::implement(IAudioVolumeDuckNotification)]
        pub struct Notify(pub Sender<Event>);

        fn text(session: &PCWSTR) -> String {
            if session.is_null() {
                return "(sem id)".to_owned();
            }
            unsafe { session.to_string() }.unwrap_or_default()
        }

        impl IAudioVolumeDuckNotification_Impl for Notify_Impl {
            fn OnVolumeDuckNotification(
                &self,
                session: &PCWSTR,
                communication_sessions: u32,
            ) -> windows::core::Result<()> {
                let _ = self.0.send(Event::Duck { session: text(session), communication_sessions });
                Ok(())
            }

            fn OnVolumeUnduckNotification(&self, session: &PCWSTR) -> windows::core::Result<()> {
                let _ = self.0.send(Event::Unduck { session: text(session) });
                Ok(())
            }
        }
    }
}
