//! As imagens das mensagens: escolher, tirar, ver em miniatura e inteira. Quem abre e reduz é o
//! Android, com as medidas daqui.

use proto::{
    ChannelId, ImageId, MessageImage,
    image::{JPEG_QUALITY, MAX_BYTES, MAX_IMAGES, THUMB_SIDE, fits},
};
use uuid::Uuid;

use crate::{
    app::{AppResult, CallApp, OFFLINE, id, known, on_runtime, refused},
    attached,
    pictures::{self, Shelf},
    profile::Size,
};

/// Como a imagem escolhida precisa ficar para subir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ImageRules {
    pub max_images: u32,
    pub max_bytes: u32,
    /// A qualidade do JPEG, de 0 a 100.
    pub quality: u8,
    pub thumb_side: u32,
}

#[uniffi::export]
#[allow(clippy::cast_possible_truncation)] // 4 e 5 MB
pub fn image_rules() -> ImageRules {
    ImageRules {
        max_images: MAX_IMAGES as u32,
        max_bytes: MAX_BYTES as u32,
        quality: JPEG_QUALITY,
        thumb_side: THUMB_SIDE,
    }
}

/// O tamanho em que uma imagem de `width` por `height` sobe, igual ao do app do computador.
#[uniffi::export]
pub fn upload_size(width: u32, height: u32) -> Size {
    let (width, height) = call_core::picture::upload_size(width, height);
    Size { width, height }
}

/// Uma imagem escolhida, pronta para subir.
#[derive(Clone, uniffi::Record)]
pub struct Chosen {
    pub jpeg: Vec<u8>,
    pub thumb: Vec<u8>,
    pub size: Size,
}

#[uniffi::export]
impl CallApp {
    /// Põe uma imagem na próxima mensagem de `channel`. Ela fica guardada até a mensagem ir.
    pub async fn attach(&self, channel: String, image: Chosen) -> AppResult<()> {
        let channel: ChannelId = known(&channel)?;
        let Chosen { jpeg, thumb, size: Size { width, height } } = image;
        if jpeg.len() > MAX_BYTES || !fits(width, height) {
            return Err(refused("Não consegui preparar essa imagem."));
        }
        let core = self.core.clone();
        let session = core.session().ok_or_else(|| refused(OFFLINE))?;
        on_runtime(async move {
            let image = MessageImage { id: ImageId(Uuid::new_v4()), width, height };
            match core.attach(&session, channel, image, &jpeg, &thumb) {
                Ok(true) => Ok(()),
                Ok(false) => Err(refused(format!("Cada mensagem leva até {MAX_IMAGES} imagens."))),
                Err(_) => Err(refused("O celular está sem espaço para guardar essa imagem.")),
            }
        })
        .await
    }

    /// Tira uma imagem da próxima mensagem.
    pub fn detach(&self, channel: &str, image: &str) {
        if let (Some(channel), Some(image)) = (id(channel), id(image)) {
            self.change(|s| {
                s.detach(channel, image);
                Vec::new()
            });
            self.tidy();
        }
    }

    /// O JPEG da miniatura. O que já desceu uma vez, ou ainda não subiu, vem do celular.
    pub async fn thumb(&self, image: String) -> AppResult<Vec<u8>> {
        let id: ImageId = known(&image)?;
        let core = self.core.clone();
        let kept = on_runtime(async move {
            Ok(attached::read_thumb(&core.dir, id)
                .or_else(|| pictures::read(&core.dir, Shelf::Thumbs, id.0)))
        });
        if let Some(jpeg) = kept.await? {
            return Ok(jpeg);
        }
        self.act(move |core, session| async move {
            let jpeg = session.api.image_thumb(id).await?;
            core.keep_picture(&session, Shelf::Thumbs, id.0, &jpeg);
            Ok(jpeg)
        })
        .await
    }

    /// O JPEG da imagem inteira. Pesada demais para guardar: desce a cada vez.
    pub async fn image(&self, image: String) -> AppResult<Vec<u8>> {
        let id: ImageId = known(&image)?;
        let core = self.core.clone();
        let mine = on_runtime(async move { Ok(attached::read(&core.dir, id)) }).await?;
        if let Some(jpeg) = mine {
            return Ok(jpeg);
        }
        self.act(move |_, session| async move { session.api.image(id).await }).await
    }
}
