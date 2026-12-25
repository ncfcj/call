//! Protótipo do Call no Android: entra numa sala do Nexus, fala, ouve e entrega os quadros da
//! tela assistida. O pacote de voz é o do desktop (`desktop/src/nexus_voice.rs`).

#[cfg(target_os = "android")]
mod audio;
#[path = "../../../../crates/voice/src/cleaner.rs"]
#[allow(dead_code)]
pub mod mic_cleaner;
#[cfg(target_os = "android")]
mod ponte;
pub mod sala;
pub mod voz;
