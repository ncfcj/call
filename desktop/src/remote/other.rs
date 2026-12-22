//! Fora do Windows o app compila, mas ninguém é controlado: a faixa não abre.

use std::sync::Arc;

use nexus_cliente::{Botao, Posicao};

use super::{Mouse, Shared};

pub struct Strip;

impl Strip {
    pub fn open(
        _label: String,
        _monitor: u64,
        _shared: Arc<Shared>,
        _cut: Box<dyn Fn() + Send>,
    ) -> Result<Self, String> {
        Err("o controle remoto só funciona no Windows".into())
    }
}

pub struct Pc;

impl Pc {
    pub fn new(_monitor: u64) -> Self {
        Self
    }
}

impl Mouse for Pc {
    fn allowed(&self, _at: Posicao) -> bool {
        false
    }
    fn go(&mut self, _at: Posicao) {}
    fn button(&mut self, _button: Botao, _down: bool, _at: Option<Posicao>) {}
    fn scroll(&mut self, _horizontal: i16, _vertical: i16, _at: Posicao) {}
}
