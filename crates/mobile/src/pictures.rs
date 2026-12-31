//! As fotos, os banners e as miniaturas que já desceram, guardados no celular. Cada id é de uma
//! imagem só: ela nunca muda, só deixa de ser usada.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use uuid::Uuid;

/// Quantas imagens ficam em cada pasta. Uma foto tem uns 15 KB; um banner ou uma miniatura, uns 50.
pub const KEPT: usize = 200;

/// Uma pasta de imagens.
#[derive(Debug, Clone, Copy)]
pub enum Shelf {
    /// As fotos e os banners dos perfis.
    Profiles,
    /// As miniaturas das conversas.
    Thumbs,
}

fn folder(dir: &Path, shelf: Shelf) -> PathBuf {
    dir.join(match shelf {
        Shelf::Profiles => "fotos",
        Shelf::Thumbs => "miniaturas",
    })
}

fn path(dir: &Path, shelf: Shelf, id: Uuid) -> PathBuf {
    folder(dir, shelf).join(id.to_string())
}

pub fn read(dir: &Path, shelf: Shelf, id: Uuid) -> Option<Vec<u8>> {
    fs::read(path(dir, shelf, id)).ok()
}

/// Grava de uma vez, e apaga as que chegaram há mais tempo se passar de [`KEPT`].
pub fn write(dir: &Path, shelf: Shelf, id: Uuid, jpeg: &[u8]) -> io::Result<()> {
    let folder = folder(dir, shelf);
    fs::create_dir_all(&folder)?;
    let new = folder.join("nova");
    fs::write(&new, jpeg)?;
    fs::rename(new, path(dir, shelf, id))?;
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
    for shelf in [Shelf::Profiles, Shelf::Thumbs] {
        let _ = fs::remove_dir_all(folder(dir, shelf));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Shelf::*, *};

    fn pid(n: usize) -> Uuid {
        Uuid::from_u128(n as u128)
    }

    #[test]
    fn a_picture_stays_until_the_account_leaves() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path(), Profiles, pid(1)), None);
        write(dir.path(), Profiles, pid(1), b"um").unwrap();
        write(dir.path(), Thumbs, pid(2), b"dois").unwrap();
        assert_eq!(read(dir.path(), Profiles, pid(2)), None, "cada uma na sua pasta");
        assert_eq!(read(dir.path(), Profiles, pid(1)).unwrap(), b"um");
        assert_eq!(read(dir.path(), Thumbs, pid(2)).unwrap(), b"dois");
        erase(dir.path());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn the_oldest_make_room() {
        let dir = tempfile::tempdir().unwrap();
        for n in 0..KEPT {
            write(dir.path(), Profiles, pid(n), b"x").unwrap();
            let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 - n as u64);
            fs::File::options()
                .write(true)
                .open(path(dir.path(), Profiles, pid(n)))
                .unwrap()
                .set_modified(at)
                .unwrap();
        }
        assert!((0..KEPT).all(|n| read(dir.path(), Profiles, pid(n)).is_some()), "todas cabem");
        write(dir.path(), Profiles, pid(KEPT), b"x").unwrap();
        let gone: Vec<_> =
            (0..=KEPT).filter(|&n| read(dir.path(), Profiles, pid(n)).is_none()).collect();
        assert_eq!(gone, [KEPT - 1], "só a que chegou há mais tempo");
    }
}
