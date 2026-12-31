//! O perfil: ver o de alguém, mudar o seu e escolher a foto e o banner.

use std::sync::{Arc, Mutex};

use call_core::crop::{Crop, ZOOM_MAX};
use proto::{
    AvatarId, UserId,
    profile::{
        AVATAR_SIDE, BANNER_HEIGHT, BANNER_WIDTH, ProfileDetails, clean_about, clean_games,
        clean_steam,
    },
};

use crate::{
    app::{AppResult, CallApp, id, known, on_runtime},
    lock,
    pictures::{self, Shelf},
    view::{Card, Profile, ProfileTexts, Status},
};

/// As duas imagens de um perfil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PictureKind {
    /// Quadrada.
    Photo,
    /// Três vezes mais largo que alto.
    Banner,
}

impl From<proto::Profile> for Profile {
    fn from(profile: proto::Profile) -> Self {
        Self {
            texts: profile.details.into(),
            banner: profile.banner.map(|id| id.to_string()),
            since_ms: profile.since.timestamp_millis(),
        }
    }
}

impl From<ProfileDetails> for ProfileTexts {
    fn from(details: ProfileDetails) -> Self {
        Self { about: details.about, games: details.games, steam: details.steam }
    }
}

/// O que foi digitado, conferido.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CheckedTexts {
    /// Como fica guardado, se está tudo certo.
    pub texts: Option<ProfileTexts>,
    /// O que está errado em cada campo.
    pub about: Option<String>,
    pub games: Option<String>,
    pub steam: Option<String>,
}

/// Confere o perfil enquanto a pessoa digita. Os jogos vêm separados por vírgulas.
#[uniffi::export]
pub fn check_texts(about: &str, games: &str, steam: &str) -> CheckedTexts {
    let typed: Vec<String> = games.split(',').map(str::to_owned).collect();
    let (about, games, steam) = (clean_about(about), clean_games(&typed), clean_steam(steam));
    let wrong = |why: Option<&&str>| why.map(|why| (*why).to_owned());
    CheckedTexts {
        about: wrong(about.as_ref().err()),
        games: wrong(games.as_ref().err()),
        steam: wrong(steam.as_ref().err()),
        texts: match (about, games, steam) {
            (Ok(about), Ok(games), Ok(steam)) => Some(ProfileTexts { about, games, steam }),
            _ => None,
        },
    }
}

#[uniffi::export]
impl CallApp {
    /// O cartão de alguém que já apareceu em alguma tela, aberto no grupo `guild` ou fora de um.
    pub fn card(&self, user: &str, guild: Option<String>) -> Option<Card> {
        self.with_state(|s| s.card(id(user)?, guild.and_then(|g| id(&g))))
    }

    pub async fn profile(&self, user: String) -> AppResult<Profile> {
        let user: UserId = known(&user)?;
        self.act(move |_, session| async move { session.api.profile(user).await })
            .await
            .map(Profile::from)
    }

    /// Troca os textos do seu perfil, todos de uma vez.
    pub async fn save_profile(&self, texts: ProfileTexts) -> AppResult<Profile> {
        let details = ProfileDetails { about: texts.about, games: texts.games, steam: texts.steam };
        self.act(move |_, session| async move { session.api.update_profile(&details).await })
            .await
            .map(Profile::from)
    }

    pub async fn set_status(&self, status: Status) -> AppResult<()> {
        self.act(move |core, session| async move {
            let me = session.api.set_status(status.into()).await?;
            core.know(&session, &me);
            Ok(())
        })
        .await
    }

    /// O JPEG de uma foto ou de um banner. O que já desceu uma vez vem do celular, também sem rede.
    pub async fn picture(&self, kind: PictureKind, picture: String) -> AppResult<Vec<u8>> {
        let id: AvatarId = known(&picture)?;
        let core = self.core.clone();
        let kept =
            on_runtime(async move { Ok(pictures::read(&core.dir, Shelf::Profiles, id.0)) }).await?;
        if let Some(jpeg) = kept {
            return Ok(jpeg);
        }
        self.act(move |core, session| async move {
            let jpeg = match kind {
                PictureKind::Photo => session.api.avatar(id).await?,
                PictureKind::Banner => session.api.banner(id).await?,
            };
            core.keep_picture(&session, Shelf::Profiles, id.0, &jpeg);
            Ok(jpeg)
        })
        .await
    }

    /// Troca a sua foto ou o seu banner e devolve o id novo. `rgb` tem três bytes por pixel, no
    /// tamanho do [`Framing::output`].
    pub async fn set_picture(&self, kind: PictureKind, rgb: Vec<u8>) -> AppResult<Option<String>> {
        self.act(move |core, session| async move {
            let id = match kind {
                PictureKind::Photo => {
                    let me = session.api.set_avatar(rgb).await?;
                    core.know(&session, &me);
                    me.avatar
                }
                PictureKind::Banner => session.api.set_banner(rgb).await?.banner,
            };
            Ok(id.map(|id| id.to_string()))
        })
        .await
    }

    pub async fn remove_picture(&self, kind: PictureKind) -> AppResult<()> {
        self.act(move |core, session| async move {
            match kind {
                PictureKind::Photo => {
                    let me = session.api.remove_avatar().await?;
                    core.know(&session, &me);
                }
                PictureKind::Banner => {
                    session.api.remove_banner().await?;
                }
            }
            Ok(())
        })
        .await
    }
}

/// O pedaço da imagem que está no quadro, em pixels dela.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct Framed {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// 1 mostra o máximo que cabe.
    pub zoom: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

/// O recorte da imagem escolhida, com as mesmas regras do app do computador.
#[derive(uniffi::Object)]
pub struct Framing {
    kind: PictureKind,
    crop: Mutex<Crop>,
}

#[uniffi::export]
impl Framing {
    #[uniffi::constructor]
    #[allow(clippy::cast_precision_loss)] // 256 ou 768
    pub fn new(kind: PictureKind, width: u32, height: u32) -> Arc<Self> {
        let Size { width: w, height: h } = output(kind);
        Arc::new(Self { kind, crop: Mutex::new(Crop::new(width, height, w as f32 / h as f32)) })
    }

    /// O tamanho que vai para o servidor.
    pub fn output(&self) -> Size {
        output(self.kind)
    }

    pub fn zoom_max(&self) -> f32 {
        ZOOM_MAX
    }

    pub fn framed(&self) -> Framed {
        framed(&lock(&self.crop))
    }

    /// Arrasta a imagem `(dx, dy)` pontos num quadro de `frame` pontos de largura, e a aproxima
    /// `zoom` vezes.
    pub fn drag(&self, dx: f32, dy: f32, frame: f32, zoom: f32) -> Framed {
        let mut crop = lock(&self.crop);
        crop.drag(dx, dy, frame);
        let zoom = crop.zoom() * zoom;
        crop.set_zoom(zoom);
        framed(&crop)
    }

    pub fn zoom_to(&self, zoom: f32) -> Framed {
        let mut crop = lock(&self.crop);
        crop.set_zoom(zoom);
        framed(&crop)
    }
}

fn output(kind: PictureKind) -> Size {
    match kind {
        PictureKind::Photo => Size { width: AVATAR_SIDE, height: AVATAR_SIDE },
        PictureKind::Banner => Size { width: BANNER_WIDTH, height: BANNER_HEIGHT },
    }
}

fn framed(crop: &Crop) -> Framed {
    let area = crop.area();
    Framed { x: area.x, y: area.y, width: area.width, height: area.height, zoom: crop.zoom() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_texts_say_what_is_wrong_in_each_field() {
        let good = check_texts(" oi ", "Celeste, , Hades,celeste", " ana ");
        let texts = ProfileTexts {
            about: "oi".into(),
            games: vec!["Celeste".into(), "Hades".into()],
            steam: "ana".into(),
        };
        assert_eq!(
            good,
            CheckedTexts { texts: Some(texts), about: None, games: None, steam: None }
        );
        let bad = check_texts(&"a".repeat(251), &"b".repeat(41), &"c".repeat(33));
        assert_eq!(bad.texts, None);
        assert_eq!(bad.about.as_deref(), Some("o sobre passa de 250 caracteres"));
        assert_eq!(bad.games.as_deref(), Some("um jogo passa de 40 caracteres"));
        assert!(bad.steam.is_some());
        let one = check_texts("", "", &"c".repeat(33));
        assert_eq!((one.texts, one.about, one.games), (None, None, None));
    }

    #[test]
    fn the_frame_has_the_shape_of_what_is_sent() {
        let photo = Framing::new(PictureKind::Photo, 400, 200);
        assert_eq!(photo.output(), Size { width: 256, height: 256 });
        let all = Framed { x: 100, y: 0, width: 200, height: 200, zoom: 1.0 };
        assert_eq!(photo.framed(), all);
        let banner = Framing::new(PictureKind::Banner, 600, 600);
        assert_eq!(banner.output(), Size { width: 768, height: 256 });
        assert_eq!(banner.framed(), Framed { x: 0, y: 200, width: 600, height: 200, zoom: 1.0 });
    }

    #[test]
    fn fingers_move_and_enlarge() {
        let photo = Framing::new(PictureKind::Photo, 400, 200);
        // No quadro de 100 pontos, cada ponto vale 2 pixels.
        let moved = photo.drag(10.0, 0.0, 100.0, 1.0);
        assert_eq!(moved, Framed { x: 80, y: 0, width: 200, height: 200, zoom: 1.0 });
        let closer = photo.drag(0.0, 0.0, 100.0, 2.0);
        assert_eq!(closer, Framed { x: 130, y: 50, width: 100, height: 100, zoom: 2.0 });
        assert_eq!(photo.drag(0.0, 0.0, 100.0, 1.5).zoom, 3.0, "a pinça soma");
        assert_eq!(photo.zoom_to(99.0).zoom, photo.zoom_max());
        assert_eq!(photo.framed().zoom, 6.0);
        assert_eq!(photo.zoom_to(1.0).width, 200);
    }
}
