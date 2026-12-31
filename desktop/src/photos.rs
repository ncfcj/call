//! As fotos e os banners de perfil: abrir e recortar a imagem que a pessoa escolhe, e guardar as
//! fotos dos outros para os avatares de todas as telas.
//!
//! As telas pedem a foto pelo id da pessoa ([`face`]), e só o que foi desenhado é baixado.

use std::{
    collections::HashMap,
    io::Cursor,
    path::Path,
    sync::{LazyLock, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use call_core::crop::Area;
use iced::{futures::Stream, widget::image::Handle};
use image::{
    DynamicImage, ImageFormat, ImageReader, Limits, Rgb, RgbImage, RgbaImage,
    imageops::{self, FilterType},
};
use proto::{
    AvatarId, User, UserId,
    profile::{AVATAR_SIDE, BANNER_HEIGHT, BANNER_WIDTH},
};
use tokio::sync::Notify;

use crate::flash;

// --- A foto que você escolhe -----------------------------------------------------------------

/// O maior arquivo que o app abre; uma foto de celular tem uns 10 MB.
const FILE_MAX: u64 = 32 * 1024 * 1024;
/// O maior lado da imagem no diálogo de recorte.
const OPEN_SIDE: u32 = 2048;

/// A imagem aberta no diálogo de recorte.
#[derive(Debug, Clone)]
pub struct Picture {
    pixels: RgbaImage,
    pub handle: Handle,
}

impl Picture {
    /// O que é transparente fica da cor `back`, já no diálogo: a prévia é o que os outros vão ver.
    pub fn new(image: DynamicImage, back: iced::Color) -> Self {
        // Achata antes de reduzir: a cor de um pixel transparente não pode vazar para a borda.
        let image = if image.color().has_alpha() { flatten(&image, back).into() } else { image };
        let image = if image.width().max(image.height()) > OPEN_SIDE {
            image.resize(OPEN_SIDE, OPEN_SIDE, FilterType::Triangle)
        } else {
            image
        };
        let pixels = image.into_rgba8();
        let handle = Handle::from_rgba(pixels.width(), pixels.height(), pixels.as_raw().clone());
        Self { pixels, handle }
    }

    pub fn size(&self) -> (u32, u32) {
        self.pixels.dimensions()
    }

    /// O recorte com `width` por `height` pixels, no formato de `proto::profile`.
    pub fn cut(&self, area: Area, width: u32, height: u32) -> Vec<u8> {
        let cut = imageops::crop_imm(&self.pixels, area.x, area.y, area.width, area.height);
        let small = imageops::resize(&*cut, width, height, FilterType::CatmullRom);
        DynamicImage::from(small).into_rgb8().into_raw()
    }
}

pub fn flatten(image: &DynamicImage, back: iced::Color) -> RgbImage {
    let (pixels, back) = (image.to_rgba8(), back.into_rgba8());
    RgbImage::from_fn(pixels.width(), pixels.height(), |x, y| {
        let [r, g, b, a] = pixels.get_pixel(x, y).0;
        let mix = |over: u8, under: u8| {
            let (over, under, a) = (u32::from(over), u32::from(under), u32::from(a));
            u8::try_from((over * a + under * (255 - a) + 127) / 255).unwrap_or(u8::MAX)
        };
        Rgb([mix(r, back[0]), mix(g, back[1]), mix(b, back[2])])
    })
}

/// Abre o arquivo escolhido para o recorte. O erro é a frase para a pessoa.
pub fn open(path: &Path, back: iced::Color) -> Result<Picture, String> {
    Ok(Picture::new(read(path)?, back))
}

/// Lê um arquivo de imagem que a pessoa escolheu, com limites de tamanho. O erro é a frase para ela.
pub fn read(path: &Path) -> Result<DynamicImage, String> {
    let size = std::fs::metadata(path).map_err(|_| "Não consegui abrir esse arquivo.")?.len();
    if size > FILE_MAX {
        return Err("Essa imagem passa de 32 MB. Escolha uma menor.".to_owned());
    }
    let bytes = std::fs::read(path).map_err(|_| "Não consegui abrir esse arquivo.")?;
    let image = flash::decode(&bytes).map_err(|err| {
        log::warn!("imagem: o arquivo não abriu ({err})");
        "Não consegui ler essa imagem. Escolha um arquivo PNG, JPG ou WebP."
    })?;
    Ok(image)
}

/// Abre o JPEG que o servidor mandou; só vale o formato e o tamanho combinados.
fn decode(jpeg: &[u8], width: u32, height: u32) -> Result<RgbaImage, String> {
    let mut reader = ImageReader::with_format(Cursor::new(jpeg), ImageFormat::Jpeg);
    let mut limits = Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    limits.max_alloc = Some(u64::from(width) * u64::from(height) * 24);
    reader.limits(limits);
    let image = reader.decode().map_err(|err| err.to_string())?;
    if (image.width(), image.height()) != (width, height) {
        return Err(format!("{} por {} pixels", image.width(), image.height()));
    }
    Ok(image.into_rgba8())
}

/// O banner de alguém, a partir do JPEG do servidor.
pub fn banner(jpeg: &[u8]) -> Result<Handle, String> {
    let image = decode(jpeg, BANNER_WIDTH, BANNER_HEIGHT)?;
    Ok(Handle::from_rgba(BANNER_WIDTH, BANNER_HEIGHT, image.into_raw()))
}

// --- As fotos dos outros ---------------------------------------------------------------------

/// Os tamanhos guardados. Reduzir uma imagem grande na hora de desenhar deixa a foto serrilhada.
const SIDES: [u16; 3] = [48, 96, 192];
/// Quantas pessoas têm a foto na memória, a uns 200 KB cada.
const KEPT: usize = 128;
/// Quem não é desenhado há este tempo dá lugar a outro.
const UNSEEN: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(60);
/// Quantas fotos descem ao mesmo tempo.
const AT_ONCE: usize = 6;

/// A foto de alguém nos [`SIDES`].
#[derive(Debug, Clone)]
pub struct Faces([Handle; SIDES.len()]);

impl Faces {
    /// A partir do JPEG do servidor.
    pub fn decode(jpeg: &[u8]) -> Result<Self, String> {
        let image = decode(jpeg, AVATAR_SIDE, AVATAR_SIDE)?;
        Ok(Self(SIDES.map(|side| {
            let side = u32::from(side);
            let small = imageops::resize(&image, side, side, FilterType::Triangle);
            Handle::from_rgba(side, side, small.into_raw())
        })))
    }

    /// O menor tamanho que ainda fica nítido em `side` pontos, contando a escala do Windows.
    fn at(&self, side: f32) -> &Handle {
        let fits = SIDES.iter().position(|have| f32::from(*have) >= side * 1.25);
        &self.0[fits.unwrap_or(SIDES.len() - 1)]
    }
}

/// O download da foto atual de alguém.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Load {
    /// Ninguém a desenhou ainda.
    Idle,
    /// Na fila, ou descendo.
    Asked,
    Done,
    Failed(Instant),
}

struct Person {
    avatar: AvatarId,
    load: Load,
    /// Enquanto a nova não chega, a anterior.
    faces: Option<Faces>,
    seen: Instant,
}

#[derive(Default)]
struct Photos {
    people: HashMap<UserId, Person>,
    queue: Vec<AvatarId>,
    loading: usize,
}

impl Photos {
    /// A foto de `user` agora.
    fn learn(&mut self, user: &User, now: Instant) {
        let Some(avatar) = user.avatar else {
            self.people.remove(&user.id);
            return;
        };
        let person = self.people.entry(user.id).or_insert(Person {
            avatar,
            load: Load::Idle,
            faces: None,
            seen: now,
        });
        if person.avatar != avatar {
            person.avatar = avatar;
            person.load = Load::Idle;
        }
    }

    /// A foto para desenhar com `side` pontos. Sem ela na memória, entra na fila; diz se entrou.
    fn face(&mut self, user: UserId, side: f32, now: Instant) -> (Option<Handle>, bool) {
        let Some(person) = self.people.get_mut(&user) else { return (None, false) };
        person.seen = now;
        let shown = person.faces.as_ref().map(|faces| faces.at(side).clone());
        let ask = match person.load {
            Load::Idle => true,
            Load::Failed(at) => now.duration_since(at) >= RETRY,
            Load::Asked | Load::Done => false,
        };
        if !ask {
            return (shown, false);
        }
        let avatar = person.avatar;
        if shown.is_none() && !self.make_room(now) {
            return (None, false);
        }
        if let Some(person) = self.people.get_mut(&user) {
            person.load = Load::Asked;
            self.queue.push(avatar);
        }
        (shown, true)
    }

    /// Abre lugar para mais uma foto, se for preciso tirando a de quem não aparece há mais tempo.
    fn make_room(&mut self, now: Instant) -> bool {
        let kept = self.people.values().filter(|p| p.faces.is_some() || p.load == Load::Asked);
        if kept.count() < KEPT {
            return true;
        }
        let oldest = self
            .people
            .values_mut()
            .filter(|p| p.faces.is_some() && now.duration_since(p.seen) >= UNSEEN)
            .min_by_key(|p| p.seen);
        let Some(person) = oldest else { return false };
        person.faces = None;
        person.load = Load::Idle;
        true
    }

    /// As próximas para baixar, até [`AT_ONCE`] ao mesmo tempo.
    fn take(&mut self) -> Vec<AvatarId> {
        let count = self.queue.len().min(AT_ONCE.saturating_sub(self.loading));
        self.loading += count;
        self.queue.drain(..count).collect()
    }

    fn loaded(&mut self, avatar: AvatarId, faces: Option<Faces>, now: Instant) {
        self.loading = self.loading.saturating_sub(1);
        // Trocada enquanto descia: esta já não é de ninguém.
        if let Some(person) = self.people.values_mut().find(|p| p.avatar == avatar) {
            person.load = if faces.is_some() { Load::Done } else { Load::Failed(now) };
            person.faces = faces.or(person.faces.take());
        }
    }
}

static PHOTOS: LazyLock<Mutex<Photos>> = LazyLock::new(Mutex::default);
/// Alguma tela pediu uma foto que ainda não desceu.
static WANTED: Notify = Notify::const_new();

fn photos() -> MutexGuard<'static, Photos> {
    PHOTOS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Esquece todas: outra pessoa entrou na conta.
pub fn clear() {
    *photos() = Photos::default();
}

/// Aprende a foto atual destas pessoas, sem baixar nada.
pub fn learn<'a>(users: impl IntoIterator<Item = &'a User>) {
    let (mut photos, now) = (photos(), Instant::now());
    for user in users {
        photos.learn(user, now);
    }
}

/// A foto de `user` para desenhar com `side` pontos, ou `None` para as iniciais.
pub fn face(user: UserId, side: f32) -> Option<Handle> {
    let (face, asked) = photos().face(user, side, Instant::now());
    if asked {
        WANTED.notify_one();
    }
    face
}

/// As próximas fotos para baixar; cada uma termina em [`loaded`].
pub fn take() -> Vec<AvatarId> {
    photos().take()
}

/// A foto chegou, ou não (`None`).
pub fn loaded(avatar: AvatarId, faces: Option<Faces>) {
    photos().loaded(avatar, faces, Instant::now());
}

/// Um aviso a cada vez que as telas pedem fotos novas.
pub fn wanted() -> impl Stream<Item = ()> {
    iced::futures::stream::unfold((), |()| async {
        WANTED.notified().await;
        Some(((), ()))
    })
}

#[cfg(test)]
mod tests {
    use image::{ExtendedColorType, Rgba, codecs::jpeg::JpegEncoder};
    use proto::profile::{AVATAR_BYTES, BANNER_BYTES};
    use uuid::Uuid;

    use super::*;

    const BACK: iced::Color = iced::Color::from_rgb8(90, 60, 30);

    fn open_file(path: &Path) -> Result<Picture, String> {
        open(path, BACK)
    }

    fn user(id: u128, avatar: Option<u128>) -> User {
        User {
            id: UserId(Uuid::from_u128(id)),
            username: "u".into(),
            display_name: "U".into(),
            avatar: avatar.map(|id| AvatarId(Uuid::from_u128(id))),
            status: Default::default(),
        }
    }

    fn jpeg_of(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let rgb = [200, 30, 30].repeat((width * height) as usize);
        JpegEncoder::new(&mut out).encode(&rgb, width, height, ExtendedColorType::Rgb8).unwrap();
        out
    }

    fn jpeg(side: u32) -> Vec<u8> {
        jpeg_of(side, side)
    }

    fn faces() -> Faces {
        Faces::decode(&jpeg(AVATAR_SIDE)).unwrap()
    }

    #[test]
    fn only_the_agreed_jpeg_opens() {
        assert!(Faces::decode(&jpeg(AVATAR_SIDE)).is_ok());
        assert!(Faces::decode(&jpeg(AVATAR_SIDE / 2)).is_err(), "outro tamanho");
        assert!(Faces::decode(&jpeg(AVATAR_SIDE * 2)).is_err(), "grande demais");
        assert!(Faces::decode(b"<svg/>").is_err());
        assert!(Faces::decode(&jpeg(AVATAR_SIDE)[..200]).is_err(), "cortado");
        let mut png = Cursor::new(Vec::new());
        RgbaImage::new(AVATAR_SIDE, AVATAR_SIDE).write_to(&mut png, ImageFormat::Png).unwrap();
        assert!(Faces::decode(png.get_ref()).is_err(), "outro formato");
        assert!(banner(&jpeg_of(BANNER_WIDTH, BANNER_HEIGHT)).is_ok());
        assert!(banner(&jpeg_of(BANNER_HEIGHT, BANNER_WIDTH)).is_err(), "em pé");
        assert!(banner(&jpeg(AVATAR_SIDE)).is_err(), "uma foto no lugar");
    }

    #[test]
    fn a_photo_is_asked_once_and_only_when_drawn() {
        let (mut photos, now) = (Photos::default(), Instant::now());
        let ana = user(1, Some(10));
        photos.learn(&ana, now);
        assert!(photos.take().is_empty(), "ninguém a desenhou");
        assert_eq!(photos.face(ana.id, 28.0, now), (None, true));
        assert_eq!(photos.face(ana.id, 28.0, now), (None, false), "já está na fila");
        assert_eq!(photos.take(), [ana.avatar.unwrap()]);
        assert!(photos.take().is_empty());

        photos.loaded(ana.avatar.unwrap(), Some(faces()), now);
        let (small, _) = photos.face(ana.id, 28.0, now);
        let (big, _) = photos.face(ana.id, 96.0, now);
        assert!(small.is_some() && big.is_some() && small != big);
        assert_eq!(photos.face(UserId(Uuid::from_u128(2)), 28.0, now), (None, false));
    }

    #[test]
    fn a_new_photo_replaces_the_old_only_when_it_arrives() {
        let (mut photos, now) = (Photos::default(), Instant::now());
        let (old, new) = (user(1, Some(10)), user(1, Some(11)));
        photos.learn(&old, now);
        photos.face(old.id, 28.0, now);
        photos.take();
        photos.learn(&new, now);
        photos.loaded(old.avatar.unwrap(), Some(faces()), now);
        assert_eq!(photos.face(new.id, 28.0, now), (None, true), "a antiga chegou tarde");
        photos.take();
        photos.loaded(new.avatar.unwrap(), Some(faces()), now);
        let (shown, _) = photos.face(new.id, 28.0, now);

        photos.learn(&user(1, Some(12)), now);
        assert_eq!(photos.face(new.id, 28.0, now), (shown, true), "a de antes, enquanto isso");
        photos.learn(&user(1, None), now);
        assert_eq!(photos.face(new.id, 28.0, now), (None, false), "tirou a foto");
    }

    #[test]
    fn a_failed_download_waits_before_trying_again() {
        let (mut photos, now) = (Photos::default(), Instant::now());
        let ana = user(1, Some(10));
        photos.learn(&ana, now);
        photos.face(ana.id, 28.0, now);
        photos.take();
        photos.loaded(ana.avatar.unwrap(), None, now);
        assert_eq!(photos.face(ana.id, 28.0, now + RETRY / 2), (None, false));
        assert_eq!(photos.face(ana.id, 28.0, now + RETRY), (None, true));
    }

    #[test]
    fn few_at_once_and_a_limit_in_memory() {
        let (mut photos, now) = (Photos::default(), Instant::now());
        let shown = faces();
        let people: Vec<User> = (0..=KEPT as u128).map(|n| user(n, Some(1000 + n))).collect();
        for user in &people {
            photos.learn(user, now);
            photos.face(user.id, 28.0, now);
        }
        assert_eq!(photos.queue.len(), KEPT, "o último ficou de fora");
        while let batch @ [_, ..] = photos.take().as_slice() {
            assert!(batch.len() <= AT_ONCE);
            assert!(photos.take().is_empty(), "espera as que estão descendo");
            for id in batch {
                photos.loaded(*id, Some(shown.clone()), now);
            }
        }
        let last = people.last().unwrap().id;
        assert_eq!(photos.face(last, 28.0, now + UNSEEN / 2), (None, false), "todos à vista");
        // A primeira some da tela, e a última toma o lugar dela.
        let later = now + UNSEEN;
        for user in &people[1..KEPT] {
            photos.face(user.id, 28.0, later);
        }
        assert_eq!(photos.face(last, 28.0, later), (None, true));
        assert!(photos.people[&people[0].id].faces.is_none());
        assert!(photos.people[&people[1].id].faces.is_some());
    }

    #[test]
    fn the_cut_has_the_agreed_size_and_no_transparency() {
        let half = RgbaImage::from_fn(300, 100, |x, _| {
            if x < 150 { Rgba([255, 255, 255, 0]) } else { Rgba([10, 200, 30, 255]) }
        });
        let picture = Picture::new(DynamicImage::from(half), BACK);
        assert_eq!(picture.size(), (300, 100));
        let area = |x| Area { x, y: 0, width: 100, height: 100 };
        let left = picture.cut(area(0), AVATAR_SIDE, AVATAR_SIDE);
        assert_eq!(left.len(), AVATAR_BYTES);
        assert!(left.as_chunks::<3>().0.iter().all(|p| *p == [90, 60, 30]));
        let right = picture.cut(area(200), AVATAR_SIDE, AVATAR_SIDE);
        assert!(right.as_chunks::<3>().0.iter().all(|p| *p == [10, 200, 30]));
        let whole = Area { x: 0, y: 0, width: 300, height: 100 };
        assert_eq!(picture.cut(whole, BANNER_WIDTH, BANNER_HEIGHT).len(), BANNER_BYTES);
    }

    #[test]
    fn hostile_files_are_refused_and_big_pictures_shrink() {
        let dir = std::env::temp_dir().join(format!("call-perfil-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        // Um PNG de poucos bytes que se diz de 60 mil por 60 mil: a bomba de descompressão.
        let mut bomb = Cursor::new(Vec::new());
        RgbaImage::new(1, 1).write_to(&mut bomb, ImageFormat::Png).unwrap();
        let mut bomb = bomb.into_inner();
        bomb[16..24].copy_from_slice(&[0, 0, 0xea, 0x60, 0, 0, 0xea, 0x60]);
        assert!(open_file(&file("bomba.png", &bomb)).is_err());
        assert!(open_file(&file("programa.png", b"MZ\x90\x00")).is_err());
        assert!(
            open_file(&file("desenho.png", b"<svg xmlns='http://www.w3.org/2000/svg'/>")).is_err()
        );
        assert!(open_file(&file("vazio.jpg", b"")).is_err());
        assert!(open_file(&dir.join("nada.png")).is_err());
        let huge = std::fs::File::create(dir.join("enorme.png")).unwrap();
        huge.set_len(FILE_MAX + 1).unwrap();
        assert!(open_file(&dir.join("enorme.png")).unwrap_err().contains("32 MB"));

        let wide = file("grande.jpg", &jpeg(OPEN_SIDE + 100));
        assert_eq!(open_file(&wide).unwrap().size(), (OPEN_SIDE, OPEN_SIDE));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
