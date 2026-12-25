//! Os sons do quadro de áudios neste PC: a cópia de cada um no disco, para tocar sem esperar a rede,
//! e a conversão para a mistura da chamada. As telas ficam em `chat/board.rs`.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

use api_client::{ApiClient, ApiError};
use call_voice::Converter;
use proto::{
    GuildId, SoundId, sound,
    soundboard::{MAX_BYTES, NAME_MAX},
};

/// Um som pronto para a mistura: mono, a 48 kHz.
pub type Samples = Arc<[f32]>;

/// `%LOCALAPPDATA%\Call\sons\{servidor}`. Fora do Windows não há cópia: cada som é baixado.
fn dir(guild: GuildId) -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("Call").join("sons").join(guild.to_string()))
}

/// O id é único por som, e o áudio dele não muda: a cópia nunca fica velha.
fn file(dir: &Path, id: SoundId) -> PathBuf {
    dir.join(format!("{id}.pcm"))
}

/// O som `id`, do disco ou, se ainda não está lá, do servidor.
pub async fn fetch(api: ApiClient, guild: GuildId, id: SoundId) -> Result<Samples, String> {
    let saved = blocking(move || {
        let pcm = fs::read(file(&dir(guild)?, id)).ok()?;
        sound::check_pcm(&pcm, MAX_BYTES).ok()?;
        Some(convert(&pcm))
    });
    if let Some(samples) = saved.await? {
        return samples;
    }
    let pcm = download(&api, guild, id).await.map_err(|err| err.to_string())?;
    blocking(move || convert(&pcm)).await?
}

/// Deixa no disco só os sons `ids` do quadro, baixando os que faltam.
pub async fn sync(api: ApiClient, guild: GuildId, ids: Vec<SoundId>) {
    let Some(dir) = dir(guild) else { return };
    let Ok(missing) = blocking(move || clean(&dir, &ids)).await else { return };
    for id in missing {
        if let Err(err) = download(&api, guild, id).await {
            log::warn!("quadro de áudios: o som {id} não baixou ({err})");
        }
    }
}

/// Você saiu do servidor: as cópias dele saem do disco.
pub async fn forget(guild: GuildId) {
    let _ = blocking(move || dir(guild).map(fs::remove_dir_all)).await;
}

async fn download(api: &ApiClient, guild: GuildId, id: SoundId) -> Result<Vec<u8>, ApiError> {
    let pcm = api.guild_sound(guild, id).await?;
    let copy = pcm.clone();
    let saved = blocking(move || dir(guild).map_or(Ok(()), |dir| save(&dir, id, &copy))).await;
    if let Ok(Err(err)) = saved {
        log::warn!("quadro de áudios: não gravei o som {id} ({err})");
    }
    Ok(pcm)
}

async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(job).await.map_err(|err| err.to_string())
}

/// Grava com outro nome e só então troca: quem lê nunca pega um som pela metade.
fn save(dir: &Path, id: SoundId, pcm: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    fs::create_dir_all(dir)?;
    let partial = dir.join(format!("{id}.{}.tmp", NEXT.fetch_add(1, Ordering::Relaxed)));
    fs::write(&partial, pcm)?;
    fs::rename(partial, file(dir, id))
}

/// Apaga de `dir` o que não é um dos `ids` e devolve os que faltam lá.
fn clean(dir: &Path, ids: &[SoundId]) -> Vec<SoundId> {
    let wanted: HashSet<PathBuf> = ids.iter().map(|id| file(dir, *id)).collect();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if !wanted.contains(&entry.path()) {
            let _ = fs::remove_file(entry.path());
        }
    }
    ids.iter().copied().filter(|id| !file(dir, *id).exists()).collect()
}

/// O PCM do servidor na taxa da mistura. Corta em [`MAX_BYTES`], diga o servidor o que disser.
pub fn convert(pcm: &[u8]) -> Result<Samples, String> {
    let pcm = &pcm[..pcm.len().min(MAX_BYTES)];
    let mut input: Vec<f32> = sound::samples(pcm).map(|s| f32::from(s) / 32_768.0).collect();
    // O conversor trabalha em blocos: um pouco de silêncio no fim empurra o último para fora.
    input.resize(input.len() + sound::RATE as usize / 25, 0.0);
    let mut out = Vec::with_capacity(input.len() * 2);
    Converter::new(sound::RATE, call_voice::RATE)?.push(&input, &mut out);
    Ok(out.into())
}

/// O nome sugerido para o som do arquivo `path`: o dele sem a extensão, no que cabe.
pub fn suggested_name(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let visible: String = stem.chars().filter(|c| !c.is_control()).collect();
    visible.trim().chars().take(NAME_MAX).collect::<String>().trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use proto::soundboard::{MAX_SECS, clean_name};

    use super::*;

    fn id(n: u128) -> SoundId {
        SoundId(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn the_folder_keeps_only_the_sounds_of_the_list() {
        let dir = std::env::temp_dir().join(format!("call-sons-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(clean(&dir, &[id(1)]), [id(1)], "sem a pasta, faltam todos");

        save(&dir, id(1), b"um").unwrap();
        save(&dir, id(1), b"um de novo").unwrap();
        save(&dir, id(2), b"dois").unwrap();
        fs::write(dir.join("3.0.tmp"), b"pela metade").unwrap();
        assert_eq!(clean(&dir, &[id(1), id(4)]), [id(4)]);
        let left: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(left, [file(&dir, id(1))]);
        assert_eq!(fs::read(&left[0]).unwrap(), b"um de novo");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_sound_reaches_the_mix_whole_at_48_khz_and_never_passes_five_seconds() {
        // 1 s de um tom de 400 Hz.
        let tone = |i: u32| (f64::from(i) * 400.0 * std::f64::consts::TAU / 24_000.0).sin();
        #[allow(clippy::cast_possible_truncation)]
        let pcm: Vec<u8> =
            (0..24_000).flat_map(|i| ((tone(i) * 16_000.0) as i16).to_le_bytes()).collect();
        let samples = convert(&pcm).unwrap();
        let last = samples.iter().rposition(|s| s.abs() > 0.05).unwrap();
        assert!((47_900..49_000).contains(&last), "o fim não se perde: {last}");
        // Meio segundo do meio, longe do começo e do fim.
        let middle = samples[12_000..36_000].windows(2);
        let crossings = middle.filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((199..=201).contains(&crossings), "o mesmo tom: {} Hz", crossings * 2);

        let long = convert(&pcm.repeat(8)).unwrap();
        let limit = (call_voice::RATE * MAX_SECS) as usize;
        assert!((limit..limit + 4_800).contains(&long.len()), "{}", long.len());
    }

    #[test]
    fn the_suggested_name_is_one_the_server_takes() {
        assert_eq!(suggested_name(Path::new("/x/Buzina de navio.mp3")), "Buzina de navio");
        for path in [format!("/x/{}.wav", "ã ".repeat(40)), "/x/a\nb.ogg".to_owned()] {
            let name = suggested_name(Path::new(&path));
            assert_eq!(clean_name(&name).unwrap(), name);
        }
    }
}
