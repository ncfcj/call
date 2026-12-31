//! O miolo do app Android. O estado mora aqui; o Kotlin manda ações e lê retratos prontos
//! ([`view`]), sem regra de negócio do lado dele.
//!
//! - [`app`]: o que o Kotlin chama ([`app::CallApp`]).
//! - [`account`]: entrar, e a conta de quem entrou.
//! - [`profile`]: a foto, o banner, o status e o resto do perfil.
//! - [`images`]: as imagens das mensagens.
//! - [`state`]: as regras, sem rede nem relógio.
//! - [`call`]: as regras da chamada; [`room`], a sala do Nexus e o som dela;
//!   [`video`], as telas e as câmeras à vista.
//! - [`gateway`]: a conexão com o servidor, que dorme e acorda com o app.
//! - [`saved`]: o que fica no celular entre uma abertura e outra; [`pictures`], as fotos e as
//!   miniaturas; [`attached`], as imagens que ainda não saíram dele.

// O UniFFI gera as funções `extern "C"` que o Kotlin chama, com `unsafe` dentro delas.
#![allow(unsafe_code)]

mod account;
pub mod app;
pub mod attached;
mod audio;
pub mod call;
pub mod film;
pub mod gateway;
pub mod images;
pub mod pictures;
pub mod profile;
pub mod room;
pub mod saved;
pub mod state;
pub mod video;
pub mod view;

uniffi::setup_scaffolding!();

fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
