//! O pacote de voz do Call e a mistura: cópia reduzida do `desktop/src/nexus_voice.rs`. No app de
//! verdade, isto vira o `crates/voice`, dividido com o desktop.

use std::collections::{HashMap, VecDeque};

/// 20 ms a 48 kHz.
pub const FRAME: usize = 960;
const RED_MAGIC: [u8; 2] = [0xFF, 0x52];
const MAIN_BITRATE: u32 = 128_000;
const BACKUP_BITRATE: u32 = 64_000;
const MAX_CONCEAL: u64 = 5;
const PREFILL: usize = FRAME * 3;
const MAX_QUEUE: usize = FRAME * 15;

const fn bytes(bitrate: u32) -> usize {
    (bitrate / 400) as usize
}

fn celt(bitrate: u32) -> ruopus::OpusEncoder {
    let mut opus = ruopus::OpusEncoder::new(1);
    opus.set_application(ruopus::Application::Audio);
    opus.set_bitrate(Some(bitrate));
    opus.set_bandwidth(ruopus::Bandwidth::FullBand);
    opus
}

pub struct Codificador {
    principal: ruopus::OpusEncoder,
    copia: ruopus::OpusEncoder,
    anterior: Vec<u8>,
}

impl Default for Codificador {
    fn default() -> Self {
        Self { principal: celt(MAIN_BITRATE), copia: celt(BACKUP_BITRATE), anterior: Vec::new() }
    }
}

impl Codificador {
    pub fn codificar(&mut self, quadro: &[f32]) -> Option<Vec<u8>> {
        let atual = self.principal.encode(quadro, bytes(MAIN_BITRATE)).ok()?;
        let copia = self.copia.encode(quadro, bytes(BACKUP_BITRATE)).ok()?;
        let anterior = std::mem::replace(&mut self.anterior, copia);
        let mut pacote = Vec::with_capacity(4 + anterior.len() + atual.len());
        pacote.extend_from_slice(&RED_MAGIC);
        pacote.extend_from_slice(&u16::try_from(anterior.len()).ok()?.to_le_bytes());
        pacote.extend_from_slice(&anterior);
        pacote.extend_from_slice(&atual);
        Some(pacote)
    }
}

fn separar(dados: &[u8]) -> Option<(&[u8], &[u8])> {
    let corpo = dados.strip_prefix(&RED_MAGIC)?;
    let (tamanho, resto) = corpo.split_first_chunk::<2>()?;
    let tamanho = usize::from(u16::from_le_bytes(*tamanho));
    (tamanho < resto.len()).then(|| resto.split_at(tamanho))
}

/// O que um pacote trouxe: as amostras e quantos quadros faltaram antes dele.
#[derive(Default)]
pub struct Recebido {
    pub amostras: Vec<f32>,
    pub faltaram: u64,
    /// Destes, os que voltaram pela cópia que vem no pacote seguinte.
    pub recuperados: u64,
}

/// O áudio que chega de uma pessoa (voz mono ou som da tela estéreo).
pub struct Chegada {
    canais: usize,
    decodificador: ruopus::OpusDecoder,
    ultimo: Option<u64>,
}

impl Chegada {
    pub fn nova(canais: usize) -> Self {
        Self { canais, decodificador: ruopus::OpusDecoder::new(canais), ultimo: None }
    }

    pub fn receber(&mut self, tempo: u64, dados: &[u8]) -> Recebido {
        let (anterior, atual) = separar(dados).unwrap_or((&[], dados));
        let mut r = Recebido::default();
        let faltam = match self.ultimo {
            Some(u) if tempo <= u => return r,
            // Uma pausa de quem fala (a porta do microfone) também aparece como buraco: só conta
            // como perda o que a ocultação do desktop trataria.
            Some(u) => ((tempo - u) / FRAME as u64).saturating_sub(1),
            None => 0,
        };
        if (1..=MAX_CONCEAL).contains(&faltam) {
            r.faltaram = faltam;
            for _ in 1..faltam {
                r.amostras.extend(self.decodificador.decode_lost(FRAME));
            }
            match self.decodificador.decode_packet(anterior) {
                Ok(a) if !anterior.is_empty() => {
                    r.amostras.extend(a);
                    r.recuperados = 1;
                }
                _ => r.amostras.extend(self.decodificador.decode_lost(FRAME)),
            }
        }
        if let Ok(a) = self.decodificador.decode_packet(atual) {
            r.amostras.extend(a);
            self.ultimo = Some(tempo);
        }
        if self.canais == 2 {
            r.amostras = r.amostras.as_chunks().0.iter().map(|[e, d]| (e + d) / 2.0).collect();
        }
        r
    }
}

/// De quem é a fila: a voz ou o som da tela de alguém.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fonte {
    Voz(u64),
    Tela(u64),
}

#[derive(Default)]
struct Fila {
    amostras: VecDeque<f32>,
    tocando: bool,
}

#[derive(Default)]
pub struct Mistura {
    filas: HashMap<Fonte, Fila>,
}

impl Mistura {
    pub fn por(&mut self, de: Fonte, amostras: &[f32]) {
        let fila = self.filas.entry(de).or_default();
        fila.amostras.extend(amostras);
        let sobra = fila.amostras.len().saturating_sub(MAX_QUEUE);
        fila.amostras.drain(..sobra);
    }

    pub fn tirar(&mut self, de: Fonte) {
        self.filas.remove(&de);
    }

    pub fn encher(&mut self, saida: &mut [f32]) {
        saida.fill(0.0);
        for fila in self.filas.values_mut() {
            if !fila.tocando {
                if fila.amostras.len() < PREFILL {
                    continue;
                }
                fila.tocando = true;
            }
            for s in &mut *saida {
                let Some(a) = fila.amostras.pop_front() else {
                    fila.tocando = false;
                    break;
                };
                *s += a;
            }
        }
        for s in saida {
            *s = s.clamp(-1.0, 1.0);
        }
    }
}
