//! O desenho dos quadros da tela compartilhada direto na GPU. Cada tela na janela tem uma
//! [`Slot`], onde quem recebe deixa o quadro mais novo (I420, como sai do decodificador), e um
//! [`Screen`], o widget que o desenha. As três partes do I420 sobem para três texturas que ficam
//! na GPU enquanto a tela aparece e só mudam de tamanho quando o quadro muda; a conversão para
//! RGB é do shader, sem passar pela CPU.
//!
//! Antes, cada quadro virava uma imagem RGBA nova do iced: a CPU convertia e a GPU alocava uma
//! textura por quadro (uns 33 MB num quadro 4K), que o driver guardava em reserva. Era daí a
//! memória alta e igual em qualquer qualidade.

use std::{
    collections::HashMap,
    fmt,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use iced::futures::{Stream, stream};
use iced::{
    Event, Point, Rectangle, mouse,
    wgpu::{self, util::DeviceExt},
    widget::{
        Action,
        shader::{self, Viewport},
    },
};
use nexus_cliente::{Botao, Posicao};
use nexus_video::Imagem;

use crate::{
    latency::Trip,
    remote::{self, Guest},
};

/// Um quadro I420 para desenhar: da captura (a prévia da sua tela e da sua câmera) ou do
/// decodificador do Nexus (com o caminho que fez, para medir o atraso).
pub enum Frame {
    Own(crate::i420::I420),
    Nexus(Imagem, Option<Trip>),
}

impl Frame {
    pub fn size(&self) -> (u32, u32) {
        match self {
            Self::Own(f) => (f.width(), f.height()),
            Self::Nexus(f, _) => (f.largura(), f.altura()),
        }
    }

    /// Os três planos e o passo de cada um.
    fn planes(&self) -> [(&[u8], u32); 3] {
        match self {
            Self::Own(f) => {
                let (w, cw) = (f.width(), f.chroma_width());
                [(f.y(), w), (f.u(), cw), (f.v(), cw)]
            }
            Self::Nexus(f, _) => {
                let (w, cw) = (f.largura(), f.largura().div_ceil(2));
                [(f.y(), w), (f.u(), cw), (f.v(), cw)]
            }
        }
    }
}

/// O quadro mais novo de uma tela: quem produz faz [`put`](Slot::put) e o de antes, se ainda não
/// foi desenhado, cai. Nunca há mais de um quadro esperando a GPU.
pub struct Slot {
    id: u64,
    frame: Mutex<Option<Frame>>,
    generation: AtomicU64,
}

impl fmt::Debug for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Slot").field("id", &self.id).finish_non_exhaustive()
    }
}

impl Slot {
    pub fn new() -> Arc<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Arc::new(Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            frame: Mutex::new(None),
            generation: AtomicU64::new(0),
        })
    }

    /// Troca o quadro guardado pelo `frame` (o de antes, se não foi desenhado, cai) e devolve o
    /// de antes, para quem quiser reaproveitar os buffers dele.
    pub fn put(&self, frame: Frame) -> Option<Frame> {
        let old = self.frame.lock().unwrap().replace(frame);
        self.generation.fetch_add(1, Ordering::Release);
        old
    }
}

/// A ponta de um produtor de quadros que não espera ninguém (o decodificador do Nexus, a
/// captura da prévia): quem desenha [`liga`](Tap::attach) uma `Slot` e recebe o tamanho de cada
/// quadro posto nela. Ninguém ligado, o produtor nem precisa trabalhar ([`Tap::wanted`]). Nada
/// acumula: a `Slot` guarda só o mais novo, e o aviso de quadro novo espera no máximo um.
#[derive(Clone, Default)]
pub struct Tap(Arc<Mutex<Option<Attached>>>);

/// A `Slot` ligada a um [`Tap`] e o aviso de quadro novo para quem desenha.
type Attached = (Arc<Slot>, tokio::sync::mpsc::Sender<(u32, u32)>);

impl fmt::Debug for Tap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("video::Tap")
    }
}

impl Tap {
    /// Liga `slot` (a de antes sai) e devolve os tamanhos dos quadros que chegam nela. Largar o
    /// stream desliga.
    pub fn attach(&self, slot: Arc<Slot>) -> impl Stream<Item = (u32, u32)> + Send + use<> {
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        *self.0.lock().unwrap() = Some((slot, tx));
        stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|size| (size, rx)) })
    }

    /// Alguém está desenhando.
    pub fn wanted(&self) -> bool {
        self.0.lock().unwrap().as_ref().is_some_and(|(_, tx)| !tx.is_closed())
    }

    /// Põe o quadro na `Slot` ligada e devolve o que estava nela (para reaproveitar). Ninguém
    /// ligado, devolve o próprio quadro.
    pub fn put(&self, frame: Frame) -> Option<Frame> {
        let mut guard = self.0.lock().unwrap();
        let Some((slot, tx)) = guard.as_ref() else { return Some(frame) };
        if tx.is_closed() {
            *guard = None;
            return Some(frame);
        }
        let size = frame.size();
        let old = slot.put(frame);
        // Cheio: o iced ainda não desenhou o anterior; o mais novo já está na `Slot`.
        let _ = tx.try_send(size);
        old
    }
}

/// O widget que desenha a [`Slot`], sem distorcer (com faixas pretas, como o `Contain`).
pub struct Screen {
    pub slot: Arc<Slot>,
    /// Você controla o computador desta tela: o mouse sobre ela vai para lá.
    pub control: Option<Control>,
}

/// Para onde vai o mouse sobre a tela, e o tamanho em que ela chega (para achar o ponto dela).
pub struct Control {
    pub guest: Arc<Guest>,
    pub size: (u32, u32),
}

impl Control {
    fn at(&self, bounds: Rectangle, at: Option<Point>, clamp: bool) -> Option<Posicao> {
        let area =
            remote::Area { x: bounds.x, y: bounds.y, width: bounds.width, height: bounds.height };
        remote::fraction(area, self.size, at.map(|p| (p.x, p.y))?, clamp)
    }

    /// Manda o que o mouse fez. `true`: o evento foi para o outro computador, e nada mais no
    /// app deve reagir a ele.
    fn handle(&self, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> bool {
        let now = Instant::now();
        let guest = &self.guest;
        // No meio de um arrasto o ponteiro pode sair da imagem: vale a borda.
        let at = self.at(bounds, cursor.position(), guest.holding());
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(at) = at {
                    guest.moved(at, now);
                }
                false
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                // Clicar na imagem leva o teclado também; clicar fora dela o traz de volta.
                guest.set_typing(at.is_some(), now);
                let (Some(button), Some(at)) = (remote_button(*button), at) else { return false };
                guest.button(button, true, Some(at), now);
                true
            }
            Event::Mouse(mouse::Event::ButtonReleased(button)) => {
                if let Some(button) = remote_button(*button) {
                    guest.button(button, false, at, now);
                }
                false
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let Some(at) = at else { return false };
                // O winit inverte a rolagem para os lados; para o Windows, positivo é a direita.
                let (x, y) = match *delta {
                    mouse::ScrollDelta::Lines { x, y } => (-x, y),
                    mouse::ScrollDelta::Pixels { x, y } => (-x / 50.0, y / 50.0),
                };
                guest.scrolled(x, y, at, now);
                true
            }
            Event::Window(iced::window::Event::Unfocused) => {
                guest.release(now);
                false
            }
            _ => false,
        }
    }
}

fn remote_button(button: mouse::Button) -> Option<Botao> {
    Some(match button {
        mouse::Button::Left => Botao::Esquerdo,
        mouse::Button::Right => Botao::Direito,
        mouse::Button::Middle => Botao::Meio,
        mouse::Button::Back => Botao::Voltar,
        mouse::Button::Forward => Botao::Avancar,
        mouse::Button::Other(_) => return None,
    })
}

impl<Message> shader::Program<Message> for Screen {
    type State = ();
    type Primitive = Picture;

    fn update(
        &self,
        _state: &mut (),
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let control = self.control.as_ref()?;
        control.handle(event, bounds, cursor).then(Action::capture)
    }

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Picture {
        Picture(self.slot.clone())
    }
}

#[derive(Debug)]
pub struct Picture(Arc<Slot>);

/// As texturas de uma tela na GPU.
struct Planes {
    size: (u32, u32),
    textures: [wgpu::Texture; 3],
    bind: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    generation: u64,
    /// Desenhada neste quadro da janela; a que não foi sai no `trim` e libera a GPU.
    used: bool,
}

pub struct Pipeline {
    render: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// A janela guarda as cores em sRGB: o shader devolve a cor linear.
    srgb: bool,
    screens: HashMap<u64, Planes>,
}

const SHADER: &str = r"
struct Params { scale: vec2<f32>, srgb: f32, pad: f32 };
@group(0) @binding(0) var y_tex: texture_2d<f32>;
@group(0) @binding(1) var u_tex: texture_2d<f32>;
@group(0) @binding(2) var v_tex: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var<uniform> params: Params;

struct Out { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    var out: Out;
    out.uv = corner;
    out.pos = vec4<f32>((corner.x * 2.0 - 1.0) * params.scale.x, (1.0 - corner.y * 2.0) * params.scale.y, 0.0, 1.0);
    return out;
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    // BT.601 em faixa limitada, o padrão do WebRTC (e do libyuv que o app usava).
    let y = (textureSample(y_tex, samp, in.uv).r - 16.0 / 255.0) * 1.164383;
    let u = textureSample(u_tex, samp, in.uv).r - 0.5;
    let v = textureSample(v_tex, samp, in.uv).r - 0.5;
    var rgb = clamp(vec3<f32>(y + 1.596027 * v, y - 0.391762 * u - 0.812968 * v, y + 2.017232 * u), vec3<f32>(0.0), vec3<f32>(1.0));
    if (params.srgb > 0.5) { rgb = to_linear(rgb); }
    return vec4<f32>(rgb, 1.0);
}
";

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tela"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tela"),
            entries: &[
                texture(0),
                texture(1),
                texture(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tela"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let render = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tela"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("tela"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Self { render, layout, sampler, srgb: format.is_srgb(), screens: HashMap::new() }
    }

    fn trim(&mut self) {
        self.screens.retain(|_, planes| std::mem::take(&mut planes.used));
    }
}

impl Pipeline {
    fn planes(&self, device: &wgpu::Device, (w, h): (u32, u32)) -> Planes {
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let texture = |width, height| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("tela"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let textures = [texture(w, h), texture(cw, ch), texture(cw, ch)];
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("tela"),
            contents: &[0; 16],
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let views: Vec<_> = textures.iter().map(|t| t.create_view(&Default::default())).collect();
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tela"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry { binding: 4, resource: uniform.as_entire_binding() },
            ],
        });
        Planes { size: (w, h), textures, bind, uniform, generation: 0, used: true }
    }
}

/// Sobe o `frame` para as texturas de `planes`.
fn upload(queue: &wgpu::Queue, planes: &Planes, frame: &Frame) {
    let (w, h) = frame.size();
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let [(y, sy), (u, su), (v, sv)] = frame.planes();
    for (texture, data, stride, size) in [
        (&planes.textures[0], y, sy, (w, h)),
        (&planes.textures[1], u, su, (cw, ch)),
        (&planes.textures[2], v, sv, (cw, ch)),
    ] {
        queue.write_texture(
            texture.as_image_copy(),
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(size.1),
            },
            wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        );
    }
}

/// Quanto do bloco (de -1 a 1 em cada eixo) o quadro ocupa sem distorcer.
#[allow(clippy::cast_precision_loss)]
fn contain(frame: (u32, u32), bounds: (f32, f32)) -> (f32, f32) {
    if frame.0 == 0 || frame.1 == 0 || bounds.0 <= 0.0 || bounds.1 <= 0.0 {
        return (1.0, 1.0);
    }
    let picture = frame.0 as f32 / frame.1 as f32;
    let block = bounds.0 / bounds.1;
    if picture > block { (1.0, block / picture) } else { (picture / block, 1.0) }
}

impl shader::Primitive for Picture {
    type Pipeline = Pipeline;

    fn prepare(
        &self,
        pipeline: &mut Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        _viewport: &Viewport,
    ) {
        let slot = &self.0;
        let generation = slot.generation.load(Ordering::Acquire);
        let stale = pipeline.screens.get(&slot.id).is_none_or(|p| p.generation != generation);
        if stale {
            let mut guard = slot.frame.lock().unwrap();
            if let Some(frame) = guard.as_mut() {
                let size = frame.size();
                if pipeline.screens.get(&slot.id).is_none_or(|p| p.size != size) {
                    let planes = pipeline.planes(device, size);
                    pipeline.screens.insert(slot.id, planes);
                }
                let planes = pipeline.screens.get_mut(&slot.id).expect("criado acima");
                upload(queue, planes, frame);
                planes.generation = generation;
                // Uma vez só: a tela que some e volta redesenha o mesmo quadro.
                let trip = if let Frame::Nexus(_, trip) = frame { trip.take() } else { None };
                drop(guard);
                if let Some(trip) = trip {
                    trip.drawn();
                }
            }
        }
        let srgb = pipeline.srgb;
        let Some(planes) = pipeline.screens.get_mut(&slot.id) else { return };
        planes.used = true;
        let (sx, sy) = contain(planes.size, (bounds.width, bounds.height));
        let params = [sx, sy, if srgb { 1.0 } else { 0.0 }, 0.0];
        let bytes: Vec<u8> = params.iter().flat_map(|f| f.to_le_bytes()).collect();
        queue.write_buffer(&planes.uniform, 0, &bytes);
    }

    fn draw(&self, pipeline: &Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        if let Some(planes) = pipeline.screens.get(&self.0.id) {
            render_pass.set_pipeline(&pipeline.render);
            render_pass.set_bind_group(0, &planes.bind, &[]);
            render_pass.draw(0..4, 0..1);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::contain;

    #[test]
    fn contain_fills_one_side_without_distortion() {
        let near =
            |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5;
        assert!(near(contain((1920, 1080), (1920.0, 1080.0)), (1.0, 1.0)));
        // Bloco mais largo: faixas dos lados.
        assert!(near(contain((1600, 900), (2000.0, 900.0)), (0.8, 1.0)));
        // Bloco mais alto: faixas em cima e embaixo.
        assert!(near(contain((1600, 900), (1600.0, 1800.0)), (1.0, 0.5)));
        assert!(near(contain((0, 0), (100.0, 100.0)), (1.0, 1.0)));
    }
}
