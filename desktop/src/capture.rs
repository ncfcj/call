//! A captura da tela e das janelas pelo Windows Graphics Capture.
//!
//! O quadro fica na GPU até o fim: a textura BGRA do Windows vira NV12 no processador de vídeo do
//! D3D11, já no tamanho de envio (a redução também é da GPU), e o codificador da placa lê esse NV12
//! de lá mesmo ([`Capturer::texture`]). Ele só desce para a memória, como [`I420`], para a prévia, as
//! miniaturas e o codificador por software. A cor é a BT.601 em faixa limitada, a mesma do libyuv
//! que o app usava e do shader de quem assiste.
//!
//! O Windows avisa quando a tela muda ([`Capturer::wait`]): ninguém fica perguntando.
//!
//! O id de uma tela é o `HMONITOR` e o de uma janela, o `HWND` (o mesmo que o `loopback` usa).

use std::time::Instant;

use crate::i420::I420;

/// Uma janela que dá para capturar: o id e o título.
pub type Target = (u64, String);

/// Uma tela que dá para capturar.
pub struct Monitor {
    pub id: u64,
    /// `None`: o Windows não respondeu.
    pub size: Option<(u32, u32)>,
    pub primary: bool,
}

#[cfg(windows)]
pub use wgc::{Capturer, hurry, minimized, monitors, windows};

#[cfg(not(windows))]
pub use other::{Capturer, hurry, minimized, monitors, windows};

/// O que o [`Capturer::grab`] fez.
#[cfg_attr(not(windows), allow(dead_code, reason = "fora do Windows nada é capturado"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grab {
    /// Há um quadro novo, que apareceu na tela neste momento.
    New(Instant),
    /// Nada mudou na tela desde o último: o quadro de antes continua valendo.
    Same,
    /// Ainda não chegou o primeiro quadro.
    Nothing,
}

#[cfg(not(windows))]
mod other {
    use std::time::Duration;

    use nexus_video::Textura;

    use super::{Grab, I420, Monitor, Target};

    /// Só o Windows precisa de cuidado.
    pub fn hurry() {}

    /// Fora do Windows não há o que capturar.
    pub fn monitors() -> Vec<Monitor> {
        Vec::new()
    }

    pub fn windows() -> Vec<Target> {
        Vec::new()
    }

    pub fn minimized(_id: u64) -> bool {
        false
    }

    pub struct Capturer;

    impl Capturer {
        pub fn open(_id: u64, _window: bool, _cursor: bool) -> Result<Self, String> {
            Err("a captura de tela só funciona no Windows".into())
        }

        pub fn source_size(&self) -> Option<(u32, u32)> {
            None
        }

        pub fn wait(&self, _limit: Duration) -> bool {
            false
        }

        pub fn grab(&mut self, _out: (u32, u32)) -> Result<Grab, String> {
            Err("a captura de tela só funciona no Windows".into())
        }

        pub fn texture(&self) -> Option<&Textura> {
            None
        }

        pub fn read(&mut self, _dest: &mut I420) -> Result<(), String> {
            Err("a captura de tela só funciona no Windows".into())
        }

        pub fn closed(&self) -> bool {
            true
        }

        pub fn start_small(&mut self, _size: (u32, u32)) -> Result<(), String> {
            Err("a captura de tela só funciona no Windows".into())
        }

        pub fn take_small(&mut self, _dest: &mut I420) -> Result<bool, String> {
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
            Arc, Condvar, Mutex, PoisonError,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };

    use nexus_video::Textura;
    use windows::{
        Foundation::{TimeSpan, TypedEventHandler},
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
                    DXGI_ERROR_WAS_STILL_DRAWING, IDXGIDevice,
                },
                Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO},
            },
            System::{
                Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
                Threading::{
                    GetCurrentProcess, GetCurrentProcessId, GetCurrentThread,
                    PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                    PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                    PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
                    PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetProcessInformation,
                    SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
                },
                WinRT::{
                    Direct3D11::{
                        CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
                    },
                    Graphics::Capture::IGraphicsCaptureItemInterop,
                },
            },
            UI::WindowsAndMessaging::{
                EnumWindows, GA_ROOT, GWL_EXSTYLE, GetAncestor, GetWindowLongW,
                GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
                IsWindowVisible, MONITORINFOF_PRIMARY, WS_EX_TOOLWINDOW,
            },
        },
    };
    use windows_core::{BOOL, IInspectable, Interface};

    use super::{Grab, I420, Monitor, Target};

    /// As telas, na ordem do Windows.
    pub fn monitors() -> Vec<Monitor> {
        unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
            let out = unsafe { &mut *(out.0 as *mut Vec<Monitor>) };
            let mut info =
                MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..MONITORINFO::default() };
            let known = unsafe { GetMonitorInfoW(m, &raw mut info) }.as_bool();
            let area = info.rcMonitor;
            out.push(Monitor {
                id: m.0 as u64,
                size: known
                    .then_some(((area.right - area.left) as u32, (area.bottom - area.top) as u32)),
                primary: known && info.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
            TRUE
        }
        let mut out: Vec<Monitor> = Vec::new();
        let ptr = LPARAM(std::ptr::from_mut(&mut out) as isize);
        let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), ptr) };
        out
    }

    /// A janela `id` está minimizada: não manda quadros.
    pub fn minimized(id: u64) -> bool {
        unsafe { IsIconic(HWND(id as *mut _)) }.as_bool()
    }

    /// As janelas abertas com título, sem as do próprio app.
    pub fn windows() -> Vec<Target> {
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

    /// Põe a thread de agora na frente das comuns, e pede ao Windows para não economizar com o app
    /// minimizado: o Windows 11 o passa para os núcleos lentos e deixa o relógio dele grosseiro, e é
    /// minimizado que ele fica enquanto a pessoa transmite um jogo. O que ele recusar fica como está.
    pub fn hurry() {
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            // Cuidar destes dois, e deixar os dois desligados.
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            StateMask: 0,
        };
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
            let _ = SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                std::ptr::from_ref(&state).cast(),
                size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            );
        }
    }

    /// O aviso do Windows de que chegou um quadro, ou de que a captura acabou.
    #[derive(Default)]
    struct Bell {
        rang: Mutex<bool>,
        waiting: Condvar,
    }

    impl Bell {
        fn ring(&self) {
            *self.rang.lock().unwrap_or_else(PoisonError::into_inner) = true;
            self.waiting.notify_all();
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
        bell: Arc<Bell>,
        pool_size: SizeInt32,
        /// A cópia do último quadro (do tamanho da fonte).
        bgra: Option<(ID3D11Texture2D, (u32, u32))>,
        /// O conversor para o tamanho de envio, refeito quando a fonte ou o envio mudam.
        convert: Option<Convert>,
        /// O conversor da prévia.
        small: Option<Convert>,
        /// Um quadro da prévia está descendo para a memória.
        small_coming: bool,
        /// O último quadro já foi convertido para o envio de agora.
        fresh: bool,
    }

    /// O processador de vídeo de um tamanho de fonte para um de envio. Clonar é barato: são
    /// referências às mesmas peças do Windows.
    #[derive(Clone)]
    struct Convert {
        from: (u32, u32),
        to: (u32, u32),
        video: ID3D11VideoContext,
        processor: ID3D11VideoProcessor,
        input: ID3D11VideoProcessorInputView,
        output: ID3D11VideoProcessorOutputView,
        nv12: Textura,
        /// A mesma textura, para copiar para a memória.
        texture: ID3D11Texture2D,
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
            // O Windows 11 24H2 segura os quadros em 60 por segundo se ninguém pede mais (1 ms, em
            // unidades de 100 ns). Os de antes não têm a opção nem o limite.
            let _ = session.SetMinUpdateInterval(TimeSpan { Duration: 10_000 });
            let _ = session.SetIsCursorCaptureEnabled(cursor);
            // Sem a borda amarela, quando o Windows deixa (o `loopback::borderless` pediu).
            let _ = session.SetIsBorderRequired(false);
            if window {
                // Os menus e os diálogos da janela também aparecem (do Windows 11 24H2 em diante).
                let _ = session.SetIncludeSecondaryWindows(true);
            }
            let closed = Arc::new(AtomicBool::new(false));
            let bell = Arc::<Bell>::default();
            let (flag, end) = (closed.clone(), bell.clone());
            let _ = item.Closed(&TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(
                move |_, _| {
                    flag.store(true, Ordering::Relaxed);
                    end.ring();
                    Ok(())
                },
            ));
            let arrived = bell.clone();
            pool.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(
                move |_, _| {
                    arrived.ring();
                    Ok(())
                },
            ))
            .map_err(|e| error("a captura não avisa os quadros", &e))?;
            session.StartCapture().map_err(|e| error("a captura não começou", &e))?;
            Ok(Self {
                device,
                context,
                winrt,
                item,
                pool,
                session,
                closed,
                bell,
                pool_size,
                bgra: None,
                convert: None,
                small: None,
                small_coming: false,
                fresh: false,
            })
        }

        /// O tamanho da tela ou da janela agora.
        pub fn source_size(&self) -> Option<(u32, u32)> {
            let size = self.item.Size().ok()?;
            (size.Width > 0 && size.Height > 0).then_some((size.Width as u32, size.Height as u32))
        }

        /// A janela fechou ou a tela sumiu: não adianta abrir de novo.
        pub fn closed(&self) -> bool {
            self.closed.load(Ordering::Relaxed)
        }

        /// Espera até `limit` por um quadro novo. `false`: nada mudou na tela.
        pub fn wait(&self, limit: Duration) -> bool {
            let rang = self.bell.rang.lock().unwrap_or_else(PoisonError::into_inner);
            let (mut rang, _) = self
                .bell
                .waiting
                .wait_timeout_while(rang, limit, |rang| !*rang)
                .unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *rang)
        }

        /// Pega o quadro mais novo e, se mudou algo, o converte na placa para o tamanho `out` (par).
        /// Erra quando a captura acabou (a janela fechou, a tela sumiu).
        pub fn grab(&mut self, out: (u32, u32)) -> Result<Grab, String> {
            if self.closed() {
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
            if self.fresh && self.convert.as_ref().is_some_and(|c| c.from == *from && c.to == out) {
                return Ok(Grab::Same);
            }
            let convert = self.converter(self.convert.as_ref(), out)?;
            let ran = convert.run();
            self.convert = Some(convert);
            ran.map_err(|e| error("a conversão falhou", &e))?;
            self.fresh = true;
            Ok(Grab::New(captured))
        }

        /// O último quadro do [`Self::grab`], na placa. Vale até o próximo.
        pub fn texture(&self) -> Option<&Textura> {
            self.convert.as_ref().map(|c| &c.nv12)
        }

        /// Traz o último quadro do [`Self::grab`] para a memória.
        pub fn read(&mut self, dest: &mut I420) -> Result<(), String> {
            let convert = self.convert.as_ref().ok_or("sem quadro")?;
            convert.download(&self.context);
            convert
                .read(&self.context, 0, dest)
                .map_err(|e| error("a leitura do quadro falhou", &e))
        }

        /// Começa a trazer o último quadro para a memória em outro tamanho (par), reduzido na placa.
        /// Não espera por ela: o [`Self::take_small`] pega o quadro quando ele chegar.
        pub fn start_small(&mut self, size: (u32, u32)) -> Result<(), String> {
            let small = self.converter(self.small.as_ref(), size)?;
            let ran = small.run();
            small.download(&self.context);
            // Sem isto os comandos podem ficar parados na fila do driver, e o quadro nunca chega.
            unsafe { self.context.Flush() };
            self.small = Some(small);
            self.small_coming = ran.is_ok();
            ran.map_err(|e| error("a redução da prévia falhou", &e))
        }

        /// O quadro do último [`Self::start_small`], se já chegou (`true`: está em `dest`).
        pub fn take_small(&mut self, dest: &mut I420) -> Result<bool, String> {
            let Some(small) = self.small.as_ref().filter(|_| self.small_coming) else {
                return Ok(false);
            };
            let flags = D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32;
            match small.read(&self.context, flags, dest) {
                Err(e) if e.code() == DXGI_ERROR_WAS_STILL_DRAWING => Ok(false),
                read => {
                    self.small_coming = false;
                    read.map(|()| true).map_err(|e| error("a leitura da prévia falhou", &e))
                }
            }
        }

        /// O conversor `now`, se ainda serve para o quadro de agora no tamanho `to`, ou um novo.
        fn converter(&self, now: Option<&Convert>, to: (u32, u32)) -> Result<Convert, String> {
            let (bgra, from) = self.bgra.as_ref().ok_or("sem quadro")?;
            if let Some(now) = now.filter(|c| c.from == *from && c.to == to) {
                return Ok(now.clone());
            }
            Convert::new(&self.device, &self.context, bgra, *from, to)
                .map_err(|e| error("o conversor de cor não abriu", &e))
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
                self.small = None;
                self.small_coming = false;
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
                nv12: Textura::nova(nv12.clone())
                    .map_err(|e| windows_core::Error::new(E_FAIL, e.to_string()))?,
                texture: nv12,
                staging,
            })
        }

        /// Converte e reduz na GPU.
        fn run(&self) -> windows_core::Result<()> {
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
            blt
        }

        /// Pede à placa a cópia do NV12 para a memória.
        fn download(&self, context: &ID3D11DeviceContext) {
            unsafe { context.CopyResource(&self.staging, &self.texture) };
        }

        /// Escreve em `dest` a cópia pedida no [`Self::download`]. Espera por ela, a não ser que
        /// `flags` diga o contrário.
        fn read(
            &self,
            context: &ID3D11DeviceContext,
            flags: u32,
            dest: &mut I420,
        ) -> windows_core::Result<()> {
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            unsafe { context.Map(&self.staging, 0, D3D11_MAP_READ, flags, Some(&mut mapped))? };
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
