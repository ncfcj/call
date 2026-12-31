//! Fora do Windows o app compila, mas ninguém é controlado: a faixa não abre.

use std::{
    sync::{Arc, Weak, mpsc::Receiver},
    thread::JoinHandle,
};

use nexus_cliente::{Acao, Botao, Posicao};

use super::{Asks, Focus, Grant, Guest, Input, Key, Shared, Target, Under};

const ONLY_WINDOWS: &str = "o controle remoto só funciona no Windows";

pub struct Strip;

pub struct Opening;

impl Strip {
    pub fn start(
        _guest: Option<String>,
        _app: u32,
        _shared: Arc<Shared>,
        _asks: Asks,
    ) -> Result<Opening, String> {
        Err(ONLY_WINDOWS.into())
    }

    pub fn open(
        _name: String,
        _app: u32,
        _shared: Arc<Shared>,
        _asks: Asks,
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
    _asks: Asks,
) -> Result<JoinHandle<()>, String> {
    Err(ONLY_WINDOWS.into())
}

pub fn help(_pipe: &str, _app: u32) -> Result<(), String> {
    Err(ONLY_WINDOWS.into())
}

pub struct Pc;

impl Pc {
    pub fn new(_target: Target, _app: u32) -> Self {
        Self
    }

    #[allow(clippy::unused_self)] // a mesma assinatura do Windows
    pub fn leave_call(&self) {}
}

impl Input for Pc {
    fn aim(&mut self, _target: Target) {}
    fn uncover(&mut self, _at: Posicao) {}
    fn under(&self, _at: Posicao) -> Under {
        Under::Blocked
    }
    fn moves_shared(&self, _at: Posicao) -> bool {
        false
    }
    fn focus(&self) -> Focus {
        Focus::Blocked
    }
    fn out_of_reach(&self, _at: Option<Posicao>) -> bool {
        false
    }
    fn key(&mut self, _key: Key, _down: bool) {}
    fn go(&mut self, _at: Posicao) {}
    fn button(&mut self, _button: Botao, _down: bool, _at: Option<Posicao>) {}
    fn scroll(&mut self, _horizontal: i16, _vertical: i16, _at: Posicao) {}
}
