//! Push-to-Talk: uma tecla global, que vale com o Call em segundo plano, e abre o microfone só
//! enquanto está apertada.

use std::{sync::Mutex, time::Duration};

use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey},
};
use iced::{Subscription, futures::SinkExt, keyboard};

/// As teclas registradas agora, no código do Windows (virtual-key).
static HOTKEYS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// A tecla é um atalho global do Call: vale aqui mesmo controlando outro computador.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_hotkey(vk: u32) -> bool {
    HOTKEYS.lock().is_ok_and(|keys| keys.contains(&vk))
}

/// As teclas que ninguém registrou como atalho. A `global-hotkey` não diz em que código do
/// Windows transformou a tecla: é a que deixa de estar livre depois do registro.
#[cfg(windows)]
#[allow(unsafe_code, reason = "só o Win32 sabe quais atalhos estão livres")]
fn free_keys() -> Vec<u32> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
    };
    // Um número que nenhum outro atalho desta thread usa.
    const PROBE: i32 = 0x3FFF;
    let free = |vk: &u32| unsafe {
        let free = RegisterHotKey(None, PROBE, MOD_NOREPEAT, *vk).is_ok();
        if free {
            let _ = UnregisterHotKey(None, PROBE);
        }
        free
    };
    (1..255).filter(free).collect()
}

#[cfg(not(windows))]
fn free_keys() -> Vec<u32> {
    Vec::new()
}

pub struct Ptt {
    manager: GlobalHotKeyManager,
    hotkey: HotKey,
    /// A tecla no código do Windows, em [`HOTKEYS`].
    vk: Option<u32>,
    /// O nome da tecla, como "F8" ou "KeyV".
    pub label: String,
    pub held: bool,
}

impl Ptt {
    /// Registra a tecla no Windows. Precisa rodar na thread da janela (o `update` do iced).
    pub fn new(code: Code) -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new().map_err(|err| err.to_string())?;
        let hotkey = HotKey::new(None, code);
        let before = free_keys();
        manager
            .register(hotkey)
            .map_err(|_| format!("a tecla {code} já é usada por outro programa"))?;
        let after = free_keys();
        let vk = before.into_iter().find(|vk| !after.contains(vk));
        if let (Some(vk), Ok(mut keys)) = (vk, HOTKEYS.lock()) {
            keys.push(vk);
        }
        Ok(Self { manager, hotkey, vk, label: code.to_string(), held: false })
    }

    /// O id que volta em [`events`].
    pub fn id(&self) -> u32 {
        self.hotkey.id()
    }
}

impl Drop for Ptt {
    fn drop(&mut self) {
        let _ = self.manager.unregister(self.hotkey);
        if let Ok(mut keys) = HOTKEYS.lock() {
            keys.retain(|vk| Some(*vk) != self.vk);
        }
    }
}

/// A tecla física de um aperto no iced, no formato da `global-hotkey` (os dois usam os nomes do
/// W3C, como "F8" e "KeyV").
pub fn code_of(event: &keyboard::Event) -> Option<Code> {
    match event {
        keyboard::Event::KeyPressed {
            physical_key: keyboard::key::Physical::Code(code), ..
        } => format!("{code:?}").parse().ok(),
        _ => None,
    }
}

/// Apertou (`true`) e soltou (`false`) uma das teclas registradas, pelo [`Ptt::id`].
pub fn events() -> Subscription<(u32, bool)> {
    Subscription::run(|| {
        iced::stream::channel(8, async |mut out| {
            // shortcut: confere a fila a cada 20 ms (o iced não acorda sozinho com ela); só roda
            // com o Push-to-Talk ligado ou com uma chamada tocando.
            loop {
                while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
                    if out.send((event.id, event.state == HotKeyState::Pressed)).await.is_err() {
                        return;
                    }
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key::Code as IcedCode;

    use super::*;

    #[test]
    fn iced_key_names_parse_as_hotkey_codes() {
        for (iced, hotkey) in [
            (IcedCode::F8, Code::F8),
            (IcedCode::KeyV, Code::KeyV),
            (IcedCode::Backquote, Code::Backquote),
            (IcedCode::CapsLock, Code::CapsLock),
            (IcedCode::Numpad0, Code::Numpad0),
        ] {
            assert_eq!(format!("{iced:?}").parse::<Code>().ok(), Some(hotkey));
        }
    }
}
