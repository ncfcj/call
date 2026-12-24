//! Fora do Windows o app compila, mas ninguém é controlado: a faixa não abre.

use std::{
    sync::{Arc, Weak, mpsc::Receiver},
    thread::JoinHandle,
};

use nexus_cliente::{Acao, Botao, Posicao};

use super::{Grant, Guest, Input, Key, Shared, Under};

const ONLY_WINDOWS: &str = "o controle remoto só funciona no Windows";

pub struct Strip;

impl Strip {
    pub fn open(
        _label: String,
        _monitor: u64,
        _shared: Arc<Shared>,
        _cut: Box<dyn Fn() + Send>,
        _release: Option<Box<dyn Fn() + Send>>,
    ) -> Result<Self, String> {
        Err(ONLY_WINDOWS.into())
    }
}

pub struct Keyboard;

impl Keyboard {
    pub fn open(_guest: Weak<Guest>) -> Result<Self, String> {
        Err(ONLY_WINDOWS.into())
    }
}

#[allow(clippy::needless_pass_by_value)] // a mesma assinatura do Windows
pub fn elevate(
    _grant: &Grant,
    _actions: Receiver<Acao>,
    _end: Arc<Shared>,
    _ready: impl FnOnce() -> Result<(), String>,
    _on_cut: Box<dyn Fn() + Send>,
) -> Result<JoinHandle<()>, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn help(_pipe: &str, _app: u32) -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}

pub struct Pc;

impl Pc {
    pub fn new(_monitor: u64, _app: u32) -> Self {
        Self
    }

    #[allow(clippy::unused_self)] // a mesma assinatura do Windows
    pub fn leave_call(&self) {}
}

impl Input for Pc {
    fn under(&self, _at: Posicao) -> Under {
        Under::Call
    }
    fn call_focused(&self) -> bool {
        true
    }
    fn out_of_reach(&self, _at: Option<Posicao>) -> bool {
        false
    }
    fn key(&mut self, _key: Key, _down: bool) {}
    fn go(&mut self, _at: Posicao) {}
    fn button(&mut self, _button: Botao, _down: bool, _at: Option<Posicao>) {}
    fn scroll(&mut self, _horizontal: i16, _vertical: i16, _at: Posicao) {}
}
