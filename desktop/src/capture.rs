//! A captura da tela e das janelas pelo Windows Graphics Capture.
//!
//! O quadro fica na GPU até o fim: a textura BGRA do Windows vira NV12 no processador de vídeo do
//! D3D11, já no tamanho de envio (a redução também é da GPU), e só esse NV12 (1,5 byte por ponto,
//! no lugar dos 4 do BGRA) desce para a memória, onde vira o [`I420`] que o codificador lê. A cor
//! é a BT.601 em faixa limitada, a mesma do libyuv que o app usava e do shader de quem assiste.
//!
//! O id de uma tela é o `HMONITOR` e o de uma janela, o `HWND` (o mesmo que o `loopback` usa).

use std::time::Instant;

use crate::i420::I420;

/// Uma tela ou uma janela que dá para capturar: o id e o título.
pub type Target = (u64, String);

#[cfg(windows)]
pub use wgc::{Capturer, list};

#[cfg(not(windows))]
pub use other::{Capturer, list};

/// O que o [`Capturer::grab`] fez.
#[cfg_attr(not(windows), allow(dead_code, reason = "fora do Windows nada é capturado"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grab {
    /// Escreveu um quadro novo, que apareceu na tela neste momento.
    New(Instant),
    /// Nada mudou na tela desde o último: o quadro de antes continua valendo.
    Same,
    /// Ainda não chegou o primeiro quadro.
    Nothing,
}

#[cfg(not(windows))]
mod other {
    use super::{Grab, I420, Target};

    /// Fora do Windows não há o que capturar.
    pub fn list(_window: bool) -> Vec<Target> {
        Vec::new()
    }

    pub struct Capturer;

    impl Capturer {
        pub fn open(_id: u64, _window: bool, _cursor: bool) -> Result<Self, String> {
            Err("a captura de tela só funciona no Windows".into())
        }

        pub fn source_size(&self) -> Option<(u32, u32)> {
            None
        }

        pub fn grab(&mut self, _out: (u32, u32), _dest: &mut I420) -> Result<Grab, String> {
            Err("a captura de tela só funciona no Windows".into())
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code, reason = "a captura e o D3D11 só existem como COM do Windows")]
// Tamanhos de tela e de janela: positivos e pequenos.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_possible_wrap)]
mod wgc {
    use std::{
        mem::ManuallyDrop,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };

    use windows::{
        Foundation::TypedEventHandler,
        Graphics::{
            Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession},
            DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
            SizeInt32,
        },
        Win32::{
            Foundation::{HMODULE, HWND, LPARAM, RECT, TRUE},
            Graphics::{
                Direct3D::{
                    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
                },
                Direct3D11::*,
                Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
                Dxgi::{
                    Common::{
                        DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_NV12, DXGI_RATIONAL,
                        DXGI_SAMPLE_DESC,
                    },
                    IDXGIDevice,
                },
                Gdi::{EnumDisplayMonitors, HDC, HMONITOR},
            },
            System::{
                Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
                Threading::GetCurrentProcessId,
                WinRT::{
                    Direct3D11::{
                        CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
                    },
                    Graphics::Capture::IGraphicsCaptureItemInterop,
                },
            },
            UI::WindowsAndMessaging::{
                EnumWindows, GA_ROOT, GWL_EXSTYLE, GetAncestor, GetWindowLongW,
                GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
                WS_EX_TOOLWINDOW,
            },
        },
    };
    use windows_core::{BOOL, IInspectable, Interface};

    use super::{Grab, I420, Target};

    /// As telas (na ordem do Windows) ou as janelas abertas com título, sem as do próprio app.
    pub fn list(window: bool) -> Vec<Target> {
        if window { windows() } else { monitors() }
    }

    fn monitors() -> Vec<Target> {
        unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
            let out = unsafe { &mut *(out.0 as *mut Vec<Target>) };
            out.push((m.0 as u64, String::new()));
            TRUE
        }
        let mut out: Vec<Target> = Vec::new();
        let ptr = LPARAM(std::ptr::from_mut(&mut out) as isize);
        let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), ptr) };
        out
    }

    fn windows() -> Vec<Target> {
        unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
            let out = unsafe { &mut *(out.0 as *mut Vec<Target>) };
            if let Some(title) = unsafe { capturable(hwnd) } {
                out.push((hwnd.0 as u64, title));
            }
            TRUE
        }
        let mut out: Vec<Target> = Vec::new();
        let ptr = LPARAM(std::ptr::from_mut(&mut out) as isize);
        let _ = unsafe { EnumWindows(Some(each), ptr) };
        out
    }

    /// O título de uma janela que aparece na barra de tarefas e não é do próprio app.
    unsafe fn capturable(hwnd: HWND) -> Option<String> {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || GetAncestor(hwnd, GA_ROOT) != hwnd {
                return None;
            }
            if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
                return None;
            }
            // Janelas "escondidas" pelo Windows (apps da loja suspensos, outras áreas de
            // trabalho) não desenham nada.
            let mut cloaked = 0u32;
            let got = DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                std::ptr::from_mut(&mut cloaked).cast(),
                size_of::<u32>() as u32,
            );
            if got.is_ok() && cloaked != 0 {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
            if pid == GetCurrentProcessId() {
                return None;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return None;
            }
            let mut buf = vec![0u16; len as usize + 1];
            let n = GetWindowTextW(hwnd, &mut buf);
            let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
            (!title.trim().is_empty()).then_some(title)
        }
    }

    /// Uma captura aberta: o item do Windows, o pool de quadros e o caminho na GPU até o NV12.
    pub struct Capturer {
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        winrt: IDirect3DDevice,
        item: GraphicsCaptureItem,
        pool: Direct3D11CaptureFramePool,
        session: GraphicsCaptureSession,
        closed: Arc<AtomicBool>,
        pool_size: SizeInt32,
        /// A cópia do último quadro (do tamanho da fonte).
        bgra: Option<(ID3D11Texture2D, (u32, u32))>,
        /// O conversor para o tamanho de envio, refeito quando a fonte ou o envio mudam.
        convert: Option<Convert>,
        /// O último quadro já foi convertido para o envio de agora.
        fresh: bool,
    }

    /// O processador de vídeo de um tamanho de fonte para um de envio.
    struct Convert {
        from: (u32, u32),
        to: (u32, u32),
        video: ID3D11VideoContext,
        processor: ID3D11VideoProcessor,
        input: ID3D11VideoProcessorInputView,
        output: ID3D11VideoProcessorOutputView,
        nv12: ID3D11Texture2D,
        staging: ID3D11Texture2D,
    }

    impl Drop for Capturer {
        fn drop(&mut self) {
            let _ = self.session.Close();
            let _ = self.pool.Close();
        }
    }

    fn error(context: &str, err: &windows_core::Error) -> String {
        format!("{context}: {}", err.message())
    }

    impl Capturer {
        /// Abre a captura da tela (`window` falso) ou da janela `id`, com ou sem o cursor.
        pub fn open(id: u64, window: bool, cursor: bool) -> Result<Self, String> {
            let (device, context) = device().map_err(|e| error("o D3D11 não abriu", &e))?;
            let interop =
                windows_core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
                    .map_err(|e| error("o Windows não tem a captura de tela", &e))?;
            let item: GraphicsCaptureItem = unsafe {
                if window {
                    interop.CreateForWindow(HWND(id as *mut _))
                } else {
                    interop.CreateForMonitor(HMONITOR(id as *mut _))
                }
            }
            .map_err(|e| error("a tela ou a janela não está mais lá", &e))?;
            let winrt: IDirect3DDevice = (|| {
                let dxgi: IDXGIDevice = device.cast()?;
                unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi) }?.cast()
            })()
            .map_err(|e| error("o D3D11 não abriu para a captura", &e))?;
            let pool_size = item.Size().map_err(|e| error("o tamanho da tela", &e))?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                &winrt,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                pool_size,
            )
            .map_err(|e| error("a captura não abriu", &e))?;
            let session =
                pool.CreateCaptureSession(&item).map_err(|e| error("a captura não abriu", &e))?;
            let _ = session.SetIsCursorCaptureEnabled(cursor);
            // Sem a borda amarela, quando o Windows deixa (o `loopback::borderless` pediu).
            let _ = session.SetIsBorderRequired(false);
            let closed = Arc::new(AtomicBool::new(false));
            let flag = closed.clone();
            let _ = item.Closed(&TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(
                move |_, _| {
                    flag.store(true, Ordering::Relaxed);
                    Ok(())
                },
            ));
            session.StartCapture().map_err(|e| error("a captura não começou", &e))?;
            Ok(Self {
                device,
                context,
                winrt,
                item,
                pool,
                session,
                closed,
                pool_size,
                bgra: None,
                convert: None,
                fresh: false,
            })
        }

        /// O tamanho da tela ou da janela agora.
        pub fn source_size(&self) -> Option<(u32, u32)> {
            let size = self.item.Size().ok()?;
            (size.Width > 0 && size.Height > 0).then_some((size.Width as u32, size.Height as u32))
        }

        /// Pega o quadro mais novo e, se mudou algo, escreve em `dest` no tamanho `out` (par).
        /// Erra quando a captura acabou (a janela fechou, a tela sumiu).
        pub fn grab(&mut self, out: (u32, u32), dest: &mut I420) -> Result<Grab, String> {
            if self.closed.load(Ordering::Relaxed) {
                return Err("a tela ou a janela fechou".into());
            }
            let mut latest = None;
            while let Ok(frame) = self.pool.TryGetNextFrame() {
                if let Some(old) = latest.replace(frame) {
                    let _ = old.Close();
                }
            }
            let mut captured = Instant::now();
            if let Some(frame) = latest {
                captured = shown_at(&frame);
                let copied = self.copy(&frame);
                let _ = frame.Close();
                copied.map_err(|e| error("a captura falhou", &e))?;
                self.fresh = false;
            }
            let Some((_, from)) = &self.bgra else { return Ok(Grab::Nothing) };
            let from = *from;
            let same_convert = self.convert.as_ref().is_some_and(|c| c.from == from && c.to == out);
            if self.fresh && same_convert {
                return Ok(Grab::Same);
            }
            if !same_convert {
                self.convert = None;
                let bgra = &self.bgra.as_ref().map(|(t, _)| t.clone()).ok_or("sem quadro")?;
                let convert = Convert::new(&self.device, &self.context, bgra, from, out)
                    .map_err(|e| error("o conversor de cor não abriu", &e))?;
                self.convert = Some(convert);
            }
            let convert = self.convert.as_ref().ok_or("sem conversor")?;
            convert.run(&self.context, dest).map_err(|e| error("a conversão falhou", &e))?;
            self.fresh = true;
            Ok(Grab::New(captured))
        }

        /// Copia o quadro do Windows para a nossa textura (do tamanho do conteúdo) e devolve o
        /// quadro ao pool. Uma janela que mudou de tamanho refaz o pool.
        fn copy(
            &mut self,
            frame: &windows::Graphics::Capture::Direct3D11CaptureFrame,
        ) -> windows_core::Result<()> {
            let content = frame.ContentSize()?;
            if content.Width <= 0 || content.Height <= 0 {
                return Ok(());
            }
            if content != self.pool_size {
                self.pool_size = content;
                self.pool.Recreate(
                    &self.winrt,
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    2,
                    content,
                )?;
            }
            let surface = frame.Surface()?;
            let access: IDirect3DDxgiInterfaceAccess = surface.cast()?;
            let texture: ID3D11Texture2D = unsafe { access.GetInterface()? };
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            unsafe { texture.GetDesc(&mut desc) };
            // O que de fato tem imagem: o conteúdo, sem passar da textura do Windows.
            let size = (
                (content.Width as u32).min(desc.Width) & !1,
                (content.Height as u32).min(desc.Height) & !1,
            );
            if size.0 < 2 || size.1 < 2 {
                return Ok(());
            }
            if self.bgra.as_ref().is_none_or(|(_, s)| *s != size) {
                let bind = (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32;
                let tex = texture_of(&self.device, size, DXGI_FORMAT_B8G8R8A8_UNORM, bind)?;
                self.bgra = Some((tex, size));
                self.convert = None;
            }
            let Some((bgra, _)) = &self.bgra else { return Ok(()) };
            let region =
                D3D11_BOX { left: 0, top: 0, front: 0, right: size.0, bottom: size.1, back: 1 };
            unsafe {
                self.context.CopySubresourceRegion(bgra, 0, 0, 0, 0, &texture, 0, Some(&region));
            }
            Ok(())
        }
    }

    /// Quando o Windows compôs o quadro. Ele conta o tempo pelo contador de desempenho (QPC): a
    /// idade do quadro é a diferença até agora.
    fn shown_at(frame: &windows::Graphics::Capture::Direct3D11CaptureFrame) -> Instant {
        let now = Instant::now();
        let age = (|| {
            let shown = frame.SystemRelativeTime().ok()?.Duration;
            let (mut count, mut rate) = (0i64, 0i64);
            unsafe {
                QueryPerformanceCounter(&mut count).ok()?;
                QueryPerformanceFrequency(&mut rate).ok()?;
            }
            // Em unidades de 100 ns, como o `TimeSpan` do Windows.
            let qpc = i128::from(count) * 10_000_000 / i128::from(rate.max(1));
            let age = u64::try_from(qpc - i128::from(shown)).ok()?;
            // Uma tela parada pode ter um quadro antigo; mais que isto é outro relógio.
            Some(Duration::from_nanos(age.checked_mul(100)?)).filter(|a| a.as_secs() < 10)
        })();
        age.and_then(|age| now.checked_sub(age)).unwrap_or(now)
    }

    impl Convert {
        fn new(
            device: &ID3D11Device,
            context: &ID3D11DeviceContext,
            bgra: &ID3D11Texture2D,
            from: (u32, u32),
            to: (u32, u32),
        ) -> windows_core::Result<Self> {
            let video_device: ID3D11VideoDevice = device.cast()?;
            let video: ID3D11VideoContext = context.cast()?;
            let rate = DXGI_RATIONAL { Numerator: 60, Denominator: 1 };
            let desc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputFrameRate: rate,
                InputWidth: from.0,
                InputHeight: from.1,
                OutputFrameRate: rate,
                OutputWidth: to.0,
                OutputHeight: to.1,
                Usage: D3D11_VIDEO_USAGE_OPTIMAL_QUALITY,
            };
            let enumerator = unsafe { video_device.CreateVideoProcessorEnumerator(&desc)? };
            let processor = unsafe { video_device.CreateVideoProcessor(&enumerator, 0)? };
            let input_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                FourCC: 0,
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 },
                },
            };
            let mut input = None;
            unsafe {
                video_device.CreateVideoProcessorInputView(
                    bgra,
                    &enumerator,
                    &input_desc,
                    Some(&mut input),
                )?;
            }
            let nv12 = texture_of(device, to, DXGI_FORMAT_NV12, D3D11_BIND_RENDER_TARGET.0 as u32)?;
            let output_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 },
                },
            };
            let mut output = None;
            unsafe {
                video_device.CreateVideoProcessorOutputView(
                    &nv12,
                    &enumerator,
                    &output_desc,
                    Some(&mut output),
                )?;
            }
            let staging = staging_of(device, to)?;
            let rect =
                |(w, h): (u32, u32)| RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
            // A entrada é RGB em faixa cheia; a saída, BT.601 em faixa limitada (16 a 235).
            let rgb_full = D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 0 };
            let bt601_limited = D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 1 << 4 };
            unsafe {
                video.VideoProcessorSetStreamColorSpace(&processor, 0, &rgb_full);
                video.VideoProcessorSetOutputColorSpace(&processor, &bt601_limited);
                video.VideoProcessorSetStreamSourceRect(&processor, 0, true, Some(&rect(from)));
                video.VideoProcessorSetStreamDestRect(&processor, 0, true, Some(&rect(to)));
                video.VideoProcessorSetOutputTargetRect(&processor, true, Some(&rect(to)));
                video.VideoProcessorSetStreamFrameFormat(
                    &processor,
                    0,
                    D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                );
            }
            Ok(Self {
                from,
                to,
                video,
                processor,
                input: input.ok_or_else(|| windows_core::Error::from_hresult(E_FAIL))?,
                output: output.ok_or_else(|| windows_core::Error::from_hresult(E_FAIL))?,
                nv12,
                staging,
            })
        }

        /// Converte e reduz na GPU, traz o NV12 para a memória e escreve em `dest`.
        fn run(&self, context: &ID3D11DeviceContext, dest: &mut I420) -> windows_core::Result<()> {
            let stream = D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: TRUE,
                pInputSurface: ManuallyDrop::new(Some(self.input.clone())),
                ..Default::default()
            };
            let blt = unsafe {
                self.video.VideoProcessorBlt(
                    &self.processor,
                    &self.output,
                    0,
                    std::slice::from_ref(&stream),
                )
            };
            drop(ManuallyDrop::into_inner(stream.pInputSurface));
            blt?;
            unsafe { context.CopyResource(&self.staging, &self.nv12) };
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            unsafe { context.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))? };
            let (w, h) = self.to;
            let pitch = mapped.RowPitch as usize;
            // No NV12 mapeado, o UV vem logo depois das `h` linhas do Y, com o mesmo passo.
            let total = pitch * h as usize * 3 / 2;
            let data = unsafe { std::slice::from_raw_parts(mapped.pData as *const u8, total) };
            let (y, uv) = data.split_at(pitch * h as usize);
            let ok = dest.fill_from_planes(y, uv, pitch, pitch, (w, h));
            unsafe { context.Unmap(&self.staging, 0) };
            if ok { Ok(()) } else { Err(windows_core::Error::from_hresult(E_FAIL)) }
        }
    }

    use windows::Win32::Foundation::E_FAIL;

    fn device() -> windows_core::Result<(ID3D11Device, ID3D11DeviceContext)> {
        let mut device = None;
        let mut context = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
        }
        let device = device.ok_or_else(|| windows_core::Error::from_hresult(E_FAIL))?;
        let context = context.ok_or_else(|| windows_core::Error::from_hresult(E_FAIL))?;
        Ok((device, context))
    }

    fn texture_of(
        device: &ID3D11Device,
        (w, h): (u32, u32),
        format: DXGI_FORMAT,
        bind: u32,
    ) -> windows_core::Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: bind,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut texture = None;
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture))? };
        texture.ok_or_else(|| windows_core::Error::from_hresult(E_FAIL))
    }

    fn staging_of(
        device: &ID3D11Device,
        (w, h): (u32, u32),
    ) -> windows_core::Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_NV12,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut texture = None;
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture))? };
        texture.ok_or_else(|| windows_core::Error::from_hresult(E_FAIL))
    }
}
