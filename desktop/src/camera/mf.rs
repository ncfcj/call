//! A câmera pelo Media Foundation do Windows (`IMFSourceReader`). O leitor converte o que a câmera
//! manda (MJPEG, YUY2 ou NV12) em NV12, e quem chama o leva para I420.

use std::ptr::null_mut;

use windows::{
    Win32::{
        Foundation::{E_ACCESSDENIED, E_POINTER},
        Media::MediaFoundation::{
            IMF2DBuffer, IMFActivate, IMFAttributes, IMFMediaSource, IMFMediaType, IMFSourceReader,
            MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
            MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_MT_DEFAULT_STRIDE,
            MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
            MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
            MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_VERSION, MFCreateAttributes,
            MFCreateMediaType, MFCreateSourceReaderFromMediaSource, MFEnumDeviceSources,
            MFMediaType_Video, MFSTARTUP_FULL, MFShutdown, MFStartup, MFVideoFormat_MJPG,
            MFVideoFormat_NV12, MFVideoFormat_YUY2,
        },
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
    },
    core::{GUID, Interface, PWSTR},
};

use super::{Format, Pixel};

/// Uma câmera ligada ao PC. `id` é o caminho do dispositivo no Windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// O COM e o Media Foundation ligados nesta thread, enquanto vive.
struct Mf {
    com: bool,
}

impl Mf {
    fn start() -> Result<Self, String> {
        // Já ligado em outro modo (S_FALSE ou RPC_E_CHANGED_MODE) também serve: só não desliga.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        if let Err(err) = unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) } {
            if com {
                unsafe { CoUninitialize() };
            }
            return Err(format!("o Media Foundation não abriu ({err})"));
        }
        Ok(Self { com })
    }
}

impl Drop for Mf {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            if self.com {
                CoUninitialize();
            }
        }
    }
}

fn attributes(size: u32) -> windows::core::Result<IMFAttributes> {
    let mut attrs = None;
    unsafe { MFCreateAttributes(&raw mut attrs, size)? };
    attrs.ok_or_else(|| windows::core::Error::from_hresult(E_POINTER))
}

/// As câmeras ligadas ao PC, na ordem do Windows.
fn enumerate() -> windows::core::Result<Vec<IMFActivate>> {
    let attrs = attributes(1)?;
    unsafe {
        attrs.SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )?;
        let mut list: *mut Option<IMFActivate> = null_mut();
        let mut count = 0u32;
        MFEnumDeviceSources(&attrs, &raw mut list, &raw mut count)?;
        let mut found = Vec::new();
        if !list.is_null() {
            for i in 0..count as usize {
                if let Some(activate) = (*list.add(i)).take() {
                    found.push(activate);
                }
            }
            CoTaskMemFree(Some(list as *const _));
        }
        Ok(found)
    }
}

fn string(activate: &IMFActivate, key: &GUID) -> Option<String> {
    let mut value = PWSTR::null();
    let mut len = 0u32;
    unsafe {
        activate.GetAllocatedString(key, &raw mut value, &raw mut len).ok()?;
        let text = value.to_string().ok();
        CoTaskMemFree(Some(value.0 as *const _));
        text
    }
}

fn device(activate: &IMFActivate) -> Option<Device> {
    Some(Device {
        id: string(activate, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK)?,
        name: string(activate, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME).unwrap_or_default(),
    })
}

/// As duas metades de 32 bits de um atributo do Media Foundation (tamanho e fps).
fn halves(value: u64) -> (u32, u32) {
    #[allow(clippy::cast_possible_truncation)]
    ((value >> 32) as u32, value as u32)
}

fn format_of(kind: &IMFMediaType) -> Option<Format> {
    unsafe {
        let subtype = kind.GetGUID(&MF_MT_SUBTYPE).ok()?;
        let (width, height) = halves(kind.GetUINT64(&MF_MT_FRAME_SIZE).ok()?);
        let (num, den) = halves(kind.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(30 << 32 | 1));
        let pixel = match subtype {
            s if s == MFVideoFormat_NV12 => Pixel::Nv12,
            s if s == MFVideoFormat_YUY2 => Pixel::Yuy2,
            s if s == MFVideoFormat_MJPG => Pixel::Mjpeg,
            _ => Pixel::Other,
        };
        let fps = (num + den / 2).checked_div(den).unwrap_or(0);
        Some(Format { width, height, fps, pixel })
    }
}

/// Uma câmera aberta, entregando NV12 no formato escolhido.
pub struct Reader {
    reader: IMFSourceReader,
    source: IMFMediaSource,
    pub format: Format,
    pub device: Device,
    stride: u32,
    _mf: Mf,
}

const STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0.cast_unsigned();

impl Reader {
    /// Abre a câmera `id` (ou a primeira, sem ela ou se ela sumiu) no formato que `pick` escolher
    /// entre os que ela anuncia.
    pub fn open(
        id: Option<&str>,
        pick: impl Fn(&[Format]) -> Option<usize>,
    ) -> Result<Self, String> {
        let mf = Mf::start()?;
        let list = enumerate().map_err(|err| format!("não consegui listar as câmeras ({err})"))?;
        let activate = id
            .and_then(|id| list.iter().find(|a| device(a).is_some_and(|d| d.id == id)))
            .or_else(|| list.first())
            .ok_or("nenhuma câmera encontrada")?;
        let found = device(activate)
            .unwrap_or_else(|| Device { id: String::new(), name: "câmera sem nome".into() });
        let source: IMFMediaSource = unsafe { activate.ActivateObject() }.map_err(|err| {
            if err.code() == E_ACCESSDENIED {
                "o Windows bloqueou a câmera. Libere em Configurações > Privacidade e segurança > \
                 Câmera"
                    .to_owned()
            } else {
                format!("a câmera não abriu ({err})")
            }
        })?;
        let opened = Self::reader(&source, pick);
        match opened {
            Ok((reader, format, stride)) => {
                Ok(Self { reader, source, format, device: found, stride, _mf: mf })
            }
            Err(err) => {
                let _ = unsafe { source.Shutdown() };
                Err(format!("a câmera não abriu ({err})"))
            }
        }
    }

    fn reader(
        source: &IMFMediaSource,
        pick: impl Fn(&[Format]) -> Option<usize>,
    ) -> windows::core::Result<(IMFSourceReader, Format, u32)> {
        unsafe {
            let attrs = attributes(1)?;
            // Converte MJPEG e YUY2 em NV12 dentro do Media Foundation.
            attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
            let reader = MFCreateSourceReaderFromMediaSource(source, &attrs)?;
            let mut native = Vec::new();
            while let Ok(kind) =
                reader.GetNativeMediaType(STREAM, native.len().try_into().unwrap_or(u32::MAX))
            {
                native.push(kind);
            }
            let formats: Vec<Format> = native
                .iter()
                .map(|k| {
                    format_of(k).unwrap_or(Format {
                        width: 0,
                        height: 0,
                        fps: 0,
                        pixel: Pixel::Other,
                    })
                })
                .collect();
            let chosen = pick(&formats).unwrap_or(0);
            if let Some(kind) = native.get(chosen) {
                reader.SetCurrentMediaType(STREAM, None, kind)?;
            }
            let out = MFCreateMediaType()?;
            out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            if let Some(f) = formats.get(chosen).filter(|f| f.width > 0) {
                out.SetUINT64(&MF_MT_FRAME_SIZE, u64::from(f.width) << 32 | u64::from(f.height))?;
                // Sem o fps, o leitor pode trocar o formato escolhido (MJPEG a 30) por um que
                // já seja do tamanho pedido sem compressão (na C920, 1080p a 5 fps).
                if let Some(rate) =
                    native.get(chosen).and_then(|k| k.GetUINT64(&MF_MT_FRAME_RATE).ok())
                {
                    out.SetUINT64(&MF_MT_FRAME_RATE, rate)?;
                }
                log::info!(
                    "câmera: formato da webcam {}x{} a {} fps ({:?})",
                    f.width,
                    f.height,
                    f.fps,
                    f.pixel
                );
            }
            reader.SetCurrentMediaType(STREAM, None, &out)?;
            let current = reader.GetCurrentMediaType(STREAM)?;
            let mut format = format_of(&current).unwrap_or_default();
            // O fps que o leitor entrega de fato (o anunciado só se ele não disser).
            if format.fps == 0
                && let Some(f) = formats.get(chosen)
            {
                format.fps = f.fps;
            }
            format.pixel = Pixel::Nv12;
            let stride = current
                .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                .ok()
                .filter(|s| s.cast_signed() > 0)
                .unwrap_or(format.width);
            Ok((reader, format, stride))
        }
    }

    /// Espera o próximo quadro e o entrega a `frame` como NV12: os bytes e o passo de cada linha.
    /// `Ok(false)` quando a volta não trouxe quadro; `Err` quando a câmera parou (tirada do USB,
    /// bloqueada no Windows).
    pub fn next(&mut self, frame: impl FnOnce(&[u8], u32)) -> Result<bool, String> {
        let mut flags = 0u32;
        let mut sample = None;
        unsafe {
            self.reader
                .ReadSample(STREAM, 0, None, Some(&raw mut flags), None, Some(&raw mut sample))
                .map_err(|err| format!("a câmera parou ({err})"))?;
        }
        let stopped = (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_ENDOFSTREAM.0).cast_unsigned();
        if flags & stopped != 0 {
            return Err("a câmera parou".into());
        }
        let Some(sample) = sample else { return Ok(false) };
        let need = |stride: u32| {
            let (h, rows) = (self.format.height as usize, self.format.height.div_ceil(2) as usize);
            stride as usize * (h + rows)
        };
        unsafe {
            let buffer = sample
                .ConvertToContiguousBuffer()
                .map_err(|err| format!("quadro da câmera ilegível ({err})"))?;
            if let Ok(plane) = buffer.cast::<IMF2DBuffer>() {
                let mut data = null_mut();
                let mut pitch = 0i32;
                if plane.Lock2D(&raw mut data, &raw mut pitch).is_ok() {
                    let ok =
                        pitch > 0 && pitch.cast_unsigned() >= self.format.width && !data.is_null();
                    if ok {
                        let pitch = pitch.cast_unsigned();
                        frame(std::slice::from_raw_parts(data, need(pitch)), pitch);
                    }
                    let _ = plane.Unlock2D();
                    return Ok(ok);
                }
            }
            let mut data = null_mut();
            let mut len = 0u32;
            buffer
                .Lock(&raw mut data, None, Some(&raw mut len))
                .map_err(|err| format!("quadro da câmera ilegível ({err})"))?;
            let ok = !data.is_null() && len as usize >= need(self.stride);
            if ok {
                frame(std::slice::from_raw_parts(data, len as usize), self.stride);
            }
            let _ = buffer.Unlock();
            Ok(ok)
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // Solta a câmera (a luz apaga) antes de desligar o Media Foundation.
        let _ = unsafe { self.source.Shutdown() };
    }
}
