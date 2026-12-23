//! O miolo do app Android. O estado mora aqui; o Kotlin manda ações e lê retratos prontos
//! ([`view`]), sem regra de negócio do lado dele.
//!
//! - [`app`]: o que o Kotlin chama ([`app::CallApp`]).
//! - [`state`]: as regras, sem rede nem relógio.
//! - [`gateway`]: a conexão com o servidor, que dorme e acorda com o app.
//! - [`saved`]: o que fica no celular entre uma abertura e outra.

// O UniFFI gera as funções `extern "C"` que o Kotlin chama, com `unsafe` dentro delas.
#![allow(unsafe_code)]

pub mod app;
pub mod gateway;
pub mod saved;
pub mod state;
pub mod view;

uniffi::setup_scaffolding!();
