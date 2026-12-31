//! As imagens escolhidas que ainda não saíram do celular: as do rascunho, as que estão subindo e as
//! que falharam. Cada uma tem o arquivo que sobe e a miniatura, e fica até a mensagem ir.

use std::{collections::HashSet, fs, io, path::Path};

use proto::ImageId;

const DIR: &str = "anexos";
const THUMB: &str = ".mini";

pub fn write(dir: &Path, id: ImageId, jpeg: &[u8], thumb: &[u8]) -> io::Result<()> {
    let folder = dir.join(DIR);
    fs::create_dir_all(&folder)?;
    fs::write(folder.join(id.to_string()), jpeg)?;
    fs::write(folder.join(format!("{id}{THUMB}")), thumb)
}

pub fn read(dir: &Path, id: ImageId) -> Option<Vec<u8>> {
    fs::read(dir.join(DIR).join(id.to_string())).ok()
}

pub fn read_thumb(dir: &Path, id: ImageId) -> Option<Vec<u8>> {
    fs::read(dir.join(DIR).join(format!("{id}{THUMB}"))).ok()
}

/// Apaga as que não estão em `ids`.
pub fn keep_only(dir: &Path, ids: &HashSet<ImageId>) {
    let ids: HashSet<String> = ids.iter().map(ImageId::to_string).collect();
    for file in fs::read_dir(dir.join(DIR)).into_iter().flatten().flatten() {
        let name = file.file_name();
        let name = name.to_string_lossy();
        if !ids.contains(name.trim_end_matches(THUMB)) {
            // Se ficar, a próxima faxina a apaga.
            let _ = fs::remove_file(file.path());
        }
    }
}

pub fn erase(dir: &Path) {
    let _ = fs::remove_dir_all(dir.join(DIR));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::fixtures::picture;

    #[test]
    fn only_what_did_not_leave_stays() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let ids = [1, 2].map(|n| picture(n).id);
        keep_only(dir, &HashSet::new());
        for id in ids {
            write(dir, id, b"inteira", b"mini").unwrap();
        }
        keep_only(dir, &HashSet::from([ids[1]]));
        assert_eq!((read(dir, ids[0]), read_thumb(dir, ids[0])), (None, None));
        assert_eq!(read(dir, ids[1]).unwrap(), b"inteira");
        assert_eq!(read_thumb(dir, ids[1]).unwrap(), b"mini");
        erase(dir);
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }
}
