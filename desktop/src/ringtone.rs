//! O toque da chamada privada recebida, em loop até atender, recusar ou a chamada desistir. É
//! gerado aqui (dois tons juntos, 1 s tocando e 2 s em silêncio), sem arquivo de som, e sai pela
//! saída escolhida nas Configurações pelo `cpal`, como o teste do microfone.

use std::sync::mpsc;

use cpal::{
    FromSample, SampleFormat, SizedSample,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

/// Os dois tons e o volume (baixo, para não assustar).
const TONES: [f32; 2] = [440.0, 480.0];
const VOLUME: f32 = 0.12;
/// 1 s tocando e 2 s em silêncio.
const ON_SECS: f32 = 1.0;
const CYCLE_SECS: f32 = 3.0;

/// O toque tocando. Ao soltar, para.
pub struct Ringer {
    stop: Option<mpsc::Sender<()>>,
}

impl Ringer {
    /// Abre a saída `output` (o id do Windows; `None` ou sumida, o padrão) numa thread própria.
    pub fn start(output: Option<String>) -> Result<Self, String> {
        let (stop, stopped) = mpsc::channel::<()>();
        let (ready, started) = mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || match open(output.as_deref()) {
            Ok(stream) => {
                let _ = ready.send(Ok(()));
                let _ = stopped.recv();
                drop(stream);
            }
            Err(err) => {
                let _ = ready.send(Err(err));
            }
        });
        started.recv().map_err(|_| "o toque não abriu".to_owned())??;
        Ok(Self { stop: Some(stop) })
    }
}

impl Drop for Ringer {
    fn drop(&mut self) {
        self.stop.take();
    }
}

/// A amostra do toque no instante `t`, em segundos.
fn sample(t: f32) -> f32 {
    if t % CYCLE_SECS >= ON_SECS {
        return 0.0;
    }
    let tau = std::f32::consts::TAU;
    TONES.iter().map(|f| (tau * f * t).sin()).sum::<f32>() * VOLUME / TONES.len() as f32
}

fn open(output: Option<&str>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let saved = output
        .and_then(|id| host.output_devices().ok()?.find(|d| d.id().is_ok_and(|d| d.id() == id)));
    let device = saved.or_else(|| host.default_output_device()).ok_or("nenhuma saída")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let (rate, channels) = (config.sample_rate(), usize::from(config.channels()));
    let stream = match config.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, &config.config(), rate, channels),
        SampleFormat::I16 => stream::<i16>(&device, &config.config(), rate, channels),
        SampleFormat::I32 => stream::<i32>(&device, &config.config(), rate, channels),
        other => return Err(format!("formato da saída sem suporte ({other})")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    rate: u32,
    channels: usize,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let mut frame = 0u64;
    #[allow(clippy::cast_precision_loss)] // taxas de áudio cabem no f32
    let rate = rate.max(1) as f32;
    // Um ciclo inteiro em quadros: o contador volta a zero sem perder a fase.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let cycle = (CYCLE_SECS * rate) as u64;
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], _: &_| {
                for out in data.chunks_mut(channels.max(1)) {
                    #[allow(clippy::cast_precision_loss)] // menor que um ciclo
                    let value = sample(frame as f32 / rate);
                    out.fill(T::from_sample_(value));
                    frame = (frame + 1) % cycle.max(1);
                }
            },
            |err| log::warn!("toque da chamada: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_one_second_then_two_of_silence() {
        let loudest = |from: f32, to: f32| {
            (0..1000)
                .map(|i| sample(from + (to - from) * i as f32 / 1000.0).abs())
                .fold(0.0, f32::max)
        };
        assert!(loudest(0.0, ON_SECS) > VOLUME / 2.0, "toca no começo do ciclo");
        assert!(loudest(ON_SECS, CYCLE_SECS) == 0.0, "silêncio no resto");
        assert!(loudest(CYCLE_SECS, CYCLE_SECS + ON_SECS) > VOLUME / 2.0, "e toca de novo");
        assert!(loudest(0.0, CYCLE_SECS) <= VOLUME, "nunca passa do volume");
    }
}
