//! As fotos e os banners que já desceram, guardados no celular. Cada id é de uma imagem só: ela
//! nunca muda, só deixa de ser usada.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use proto::AvatarId;

/// Quantas imagens ficam. Uma foto tem uns 15 KB; um banner, uns 50 KB.
pub const KEPT: usize = 200;

const DIR: &str = "fotos";

fn path(dir: &Path, id: AvatarId) -> PathBuf {
    dir.join(DIR).join(id.to_string())
}

pub fn read(dir: &Path, id: AvatarId) -> Option<Vec<u8>> {
    fs::read(path(dir, id)).ok()
}

/// Grava de uma vez, e apaga as que chegaram há mais tempo se passar de [`KEPT`].
pub fn write(dir: &Path, id: AvatarId, jpeg: &[u8]) -> io::Result<()> {
    let folder = dir.join(DIR);
    fs::create_dir_all(&folder)?;
    let new = folder.join("nova");
    fs::write(&new, jpeg)?;
    fs::rename(new, path(dir, id))?;
    let mut kept: Vec<(SystemTime, PathBuf)> = fs::read_dir(folder)?
        .flatten()
        .filter_map(|file| Some((file.metadata().ok()?.modified().ok()?, file.path())))
        .collect();
    kept.sort();
    let extra = kept.len().saturating_sub(KEPT);
    for (_, old) in &kept[..extra] {
        fs::remove_file(old)?;
    }
    Ok(())
}

pub fn erase(dir: &Path) {
    let _ = fs::remove_dir_all(dir.join(DIR));
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use uuid::Uuid;

    use super::*;

    fn aid(n: usize) -> AvatarId {
        AvatarId(Uuid::from_u128(n as u128))
    }

    #[test]
    fn a_picture_stays_until_the_account_leaves() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path(), aid(1)), None);
        write(dir.path(), aid(1), b"um").unwrap();
        write(dir.path(), aid(2), b"dois").unwrap();
        assert_eq!(read(dir.path(), aid(1)).unwrap(), b"um");
        assert_eq!(read(dir.path(), aid(2)).unwrap(), b"dois");
        erase(dir.path());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn the_oldest_make_room() {
        let dir = tempfile::tempdir().unwrap();
        for n in 0..KEPT {
            write(dir.path(), aid(n), b"x").unwrap();
            let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 - n as u64);
            fs::File::options()
                .write(true)
                .open(path(dir.path(), aid(n)))
                .unwrap()
                .set_modified(at)
                .unwrap();
        }
        assert!((0..KEPT).all(|n| read(dir.path(), aid(n)).is_some()), "todas cabem");
        write(dir.path(), aid(KEPT), b"x").unwrap();
        let gone: Vec<_> = (0..=KEPT).filter(|&n| read(dir.path(), aid(n)).is_none()).collect();
        assert_eq!(gone, [KEPT - 1], "só a que chegou há mais tempo");
    }
}
