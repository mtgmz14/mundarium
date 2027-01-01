//! Renderer for graphics cards: Direct3D 12, Vulkan and Metal through wgpu.
use super::cam::View;
use super::cabinet::{self, Solid};
use super::env::Env;
use super::ground::{self, Ground};
use super::mesh::Vertex;
use super::noise;
use super::scene::{Inst, Library, Misc, Scene, Sprite};
use crate::ui::paint::{Paint, Quad};
use bytemuck::{Pod, Zeroable, cast_slice};
use glam::{Mat4, Vec3, vec2, vec3};
use mundarium_sim::map::CHUNK;
use mundarium_sim::util::smooth;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, atomic::{AtomicU8, Ordering}};
use std::time::Duration;
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Quality { pub scale: f32, pub msaa: u32, pub shadow: u32, pub bloom: bool, pub detail: f32 }
impl Default for Quality { fn default() -> Self { Quality { scale: 1.0, msaa: 4, shadow: 2048, bloom: true, detail: 1.0 } } }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    vp: [[f32; 4]; 4], inv: [[f32; 4]; 4], lvp: [[f32; 4]; 4], eye: [f32; 4], right: [f32; 4], up: [f32; 4], fwd: [f32; 4], sun: [f32; 4], sun_col: [f32; 4], sky: [f32; 4], low: [f32; 4], fog: [f32; 4],
    map: [f32; 4], wind: [f32; 4], veil: [f32; 4], opts: [f32; 4], over: [f32; 4], pal: [[f32; 4]; ground::PALETTE],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Look { texel: [f32; 4], grade: [f32; 4] }

struct Grow { buf: wgpu::Buffer, cap: u64, usage: wgpu::BufferUsages }
impl Grow {
    fn new(dev: &wgpu::Device, usage: wgpu::BufferUsages) -> Grow { let usage = usage | wgpu::BufferUsages::COPY_DST; Grow { buf: dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: 65536, usage, mapped_at_creation: false }), cap: 65536, usage } }
    fn fill(&mut self, dev: &wgpu::Device, q: &wgpu::Queue, data: &[u8]) {
        if data.is_empty() { return; }
        if data.len() as u64 > self.cap { self.cap = (data.len() as u64 * 3 / 2).next_multiple_of(4096); self.buf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: self.cap, usage: self.usage, mapped_at_creation: false }); }
        q.write_buffer(&self.buf, 0, data);
    }
}

/// A buffer with these contents. The quicker way over mapped memory ends the program when the card has just gone away.
fn filled(dev: &wgpu::Device, q: &wgpu::Queue, data: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    let b = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (data.len() as u64).next_multiple_of(4).max(4), usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    if !data.is_empty() { q.write_buffer(&b, 0, data); }
    b
}

/// Every picture ends with its number being copied from one place in the memory of the card to another. When the number does not
/// arrive, the card has thrown the picture away, and with it the land that was sent along. Metal does so to a card with too much
/// to do, and tells nobody.
struct Pulse { from: wgpu::Buffer, to: Vec<Beat>, n: u32 }
struct Beat { buf: wgpu::Buffer, state: Arc<AtomicU8>, n: u32 }
const FREE: u8 = 0;
const SENT: u8 = 1;
const HERE: u8 = 2;
impl Pulse {
    fn new(dev: &wgpu::Device) -> Pulse {
        let make = |usage| dev.create_buffer(&wgpu::BufferDescriptor { label: Some("pulse"), size: 4, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Pulse { from: make(wgpu::BufferUsages::COPY_SRC), to: (0..4).map(|_| Beat { buf: make(wgpu::BufferUsages::MAP_READ), state: Arc::new(AtomicU8::new(FREE)), n: 0 }).collect(), n: 0 }
    }
    /// Adds the next number to the end of a picture.
    fn beat(&mut self, q: &wgpu::Queue, enc: &mut wgpu::CommandEncoder) -> Option<usize> {
        let i = self.to.iter().position(|b| b.state.load(Ordering::Acquire) == FREE)?;
        self.n = self.n % 0xffff_fff0 + 1;
        q.write_buffer(&self.from, 0, &self.n.to_ne_bytes());
        enc.copy_buffer_to_buffer(&self.from, 0, &self.to[i].buf, 0, 4);
        self.to[i].n = self.n;
        Some(i)
    }
    /// Asks for the number once the picture has been sent off.
    fn listen(&self, i: Option<usize>) {
        let Some(b) = i.map(|i| &self.to[i]) else { return };
        b.state.store(SENT, Ordering::Release);
        let s = b.state.clone();
        // Without an answer the whole card is gone, and that is told in another way.
        b.buf.map_async(wgpu::MapMode::Read, .., move |r| if r.is_ok() { s.store(HERE, Ordering::Release); });
    }
    /// Whether every number that has come back is the right one.
    fn sound(&self) -> bool {
        let mut good = true;
        for b in self.to.iter().filter(|b| b.state.load(Ordering::Acquire) == HERE) {
            good &= b.buf.get_mapped_range(..).is_ok_and(|d| d[..] == b.n.to_ne_bytes());
            b.buf.unmap();
            b.state.store(FREE, Ordering::Release);
        }
        good
    }
}

/// Textures describing one world.
struct Land { w: u32, h: u32, height: wgpu::Texture, wet: wgpu::Texture, norm: wgpu::Texture, mats: [wgpu::Texture; 3], cell: wgpu::Texture, road: wgpu::Texture, light: wgpu::Texture, over: wgpu::Texture, bind: wgpu::BindGroup, solids: wgpu::Buffer, solid_n: u32, /** Number of the picture whose lamps it has. */ glow: u32 }
struct Targets { size: (u32, u32), inner: (u32, u32), msaa: u32, colour: Option<wgpu::TextureView>, depth: wgpu::TextureView, hdr: wgpu::TextureView, bloom: Vec<wgpu::TextureView>, binds: Vec<wgpu::BindGroup>, looks: Vec<wgpu::Buffer>, out: wgpu::Texture }
struct Pipes { land: wgpu::RenderPipeline, water: wgpu::RenderPipeline, thing: wgpu::RenderPipeline, puff: wgpu::RenderPipeline, solid: wgpu::RenderPipeline, land_shadow: wgpu::RenderPipeline, thing_shadow: wgpu::RenderPipeline }

pub struct Gpu {
    pub name: String,
    dev: wgpu::Device, queue: wgpu::Queue,
    surf: Option<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration)>,
    out_fmt: wgpu::TextureFormat,
    quality: Quality,
    world: wgpu::BindGroupLayout, screen: wgpu::BindGroupLayout, shade: wgpu::BindGroupLayout,
    module: wgpu::ShaderModule,
    s_lin: wgpu::Sampler, s_rep: wgpu::Sampler, s_cmp: wgpu::Sampler,
    globals: wgpu::Buffer, noise: wgpu::TextureView, wave: wgpu::TextureView, sheet: wgpu::TextureView, cloud: wgpu::Texture,
    pipes: Pipes, bright: wgpu::RenderPipeline, down: wgpu::RenderPipeline, up: wgpu::RenderPipeline, grade: wgpu::RenderPipeline,
    vb: wgpu::Buffer, ib: wgpu::Buffer, ranges: Vec<(u32, u32)>,
    grids: wgpu::Buffer, grid_ranges: [(u32, u32); 3],
    inst: Grow, puffs: Grow, patches: Grow, water: Grow, casters: Grow,
    /** The map laid over the land shows countries. */ lines: bool,
    /** Depths as the sun sees them: of things and, half as fine, of the land. */ shadow: [wgpu::TextureView; 2], shadow_bind: wgpu::BindGroup, no_shadow: wgpu::BindGroup,
    land: Option<Land>, targets: Option<Targets>, ui: Board,
    /// Pictures the card may still be at work on, the oldest first.
    flying: VecDeque<wgpu::SubmissionIndex>,
    pulse: Pulse,
    /** The next picture is to get lost. */ waste: bool,
    /// What the driver had to say when something went wrong. It speaks whenever it likes, on any thread.
    trouble: Arc<Mutex<Option<String>>>,
}
pub const CLOUD: u32 = 128;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

fn half(v: f32) -> u16 {
    let b = v.to_bits();
    let (s, e, m) = ((b >> 16 & 0x8000) as u16, (b >> 23 & 255) as i32 - 112, b & 0x7f_ffff);
    if e <= 0 { return s; }
    if e >= 31 { return s | 0x7bff; }
    s | ((e as u16) << 10) | (m >> 13) as u16
}

impl Gpu {
    /// Opens the best available card. Software adapters are refused unless `any` is set, because the game has a better
    /// renderer of its own for machines without one.
    pub fn new(target: Option<wgpu::SurfaceTarget<'static>>, size: (u32, u32), quality: Quality, lib: &Library, any: bool) -> Result<Gpu, String> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::PRIMARY;
        let inst = wgpu::Instance::new(desc);
        let surface = target.map(|t| inst.create_surface(t)).transpose().map_err(|e| e.to_string())?;
        let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: surface.as_ref(), ..Default::default() })).map_err(|e| e.to_string())?;
        let info = ad.get_info();
        if info.device_type == wgpu::DeviceType::Cpu && !any { return Err(format!("only a software adapter is present ({})", info.name)); }
        let limits = wgpu::Limits { max_texture_dimension_2d: ad.limits().max_texture_dimension_2d.min(16384), ..Default::default() };
        let (dev, queue) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() })).map_err(|e| e.to_string())?;
        // A driver that starts anew must not take the game with it.
        let trouble: Arc<Mutex<Option<String>>> = Default::default();
        let (a, b) = (trouble.clone(), trouble.clone());
        let tell = |to: &Mutex<Option<String>>, what: String| { to.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(what); };
        dev.set_device_lost_callback(move |how, why| tell(&a, if why.trim().is_empty() { format!("device lost, {how:?}") } else { why }));
        dev.on_uncaptured_error(Arc::new(move |e: wgpu::Error| tell(&b, e.to_string())));
        let surf = match surface {
            None => None,
            Some(s) => {
                let caps = s.get_capabilities(&ad);
                let format = caps.formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm)).or(caps.formats.first().copied()).ok_or("the window cannot be drawn to")?;
                let mut c = s.get_default_config(&ad, size.0.max(1), size.1.max(1)).ok_or("the window cannot be drawn to")?;
                c.format = format;
                c.present_mode = wgpu::PresentMode::AutoVsync;
                c.desired_maximum_frame_latency = 2;
                s.configure(&dev, &c);
                Some((s, c))
            }
        };
        let out_fmt = surf.as_ref().map_or(wgpu::TextureFormat::Rgba8Unorm, |s| s.1.format);
        let common = include_str!("wgsl/common.wgsl");
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("world"), source: wgpu::ShaderSource::Wgsl(format!("{common}\n{}\n{}", include_str!("wgsl/land.wgsl"), include_str!("wgsl/things.wgsl")).into()) });
        let post = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("post"), source: wgpu::ShaderSource::Wgsl(include_str!("wgsl/post.wgsl").into()) });

        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let tex = |b: u32, filterable: bool| wgpu::BindGroupLayoutEntry { binding: b, visibility: vf, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let smp = |b: u32, t| wgpu::BindGroupLayoutEntry { binding: b, visibility: vf, ty: wgpu::BindingType::Sampler(t), count: None };
        let uni = |b: u32| wgpu::BindGroupLayoutEntry { binding: b, visibility: vf, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let mut e = vec![uni(0), smp(1, wgpu::SamplerBindingType::Filtering), smp(2, wgpu::SamplerBindingType::Filtering), smp(3, wgpu::SamplerBindingType::Comparison), tex(4, false)];
        e.extend((5..18).map(|b| tex(b, true)));
        let world = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("world"), entries: &e });
        let shade = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("shadow"), entries: &[0, 1].map(|binding| wgpu::BindGroupLayoutEntry { binding, visibility: vf, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None }) });
        let screen = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("screen"), entries: &[tex(0, true), smp(1, wgpu::SamplerBindingType::Filtering), tex(2, true), uni(3)] });
        let sampler = |rep: bool, mips: bool, cmp: Option<wgpu::CompareFunction>| { let a = if rep { wgpu::AddressMode::Repeat } else { wgpu::AddressMode::ClampToEdge }; dev.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: a, address_mode_v: a, address_mode_w: a, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: if mips { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest }, compare: cmp, anisotropy_clamp: 1, ..Default::default() }) };
        let (s_lin, s_rep, s_cmp) = (sampler(false, false, None), sampler(true, true, None), sampler(false, false, Some(wgpu::CompareFunction::LessEqual)));

        let mipped = |data: Vec<[u8; 4]>, side: usize| {
            let m = noise::mips(data, side);
            let flat: Vec<u8> = m.iter().flat_map(|l| cast_slice::<[u8; 4], u8>(l).to_vec()).collect();
            dev.create_texture_with_data(&queue, &desc2(side as u32, side as u32, m.len() as u32, 1, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST), wgpu::util::TextureDataOrder::LayerMajor, &flat).create_view(&Default::default())
        };
        let noise_v = mipped(noise::noise(), noise::NOISE);
        let wave = mipped(noise::wave(), noise::NOISE);
        let sheet = dev.create_texture_with_data(&queue, &desc2(noise::SHEET as u32, noise::SHEET as u32, 1, 1, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST), wgpu::util::TextureDataOrder::LayerMajor, cast_slice(&noise::sheet())).create_view(&Default::default());
        let cloud = dev.create_texture(&desc2(CLOUD, CLOUD, 1, 1, wgpu::TextureFormat::R8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST));
        let globals = dev.create_buffer(&wgpu::BufferDescriptor { label: Some("globals"), size: size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });

        // All models share one pair of buffers. The numbers of corners count from its beginning: some drivers (Apple's for
        // virtual machines) take only 16 bits of a separate base and would draw houses in place of people.
        let (mut verts, mut index, mut ranges) = (Vec::<Vertex>::new(), Vec::<u32>::new(), vec![]);
        for m in &lib.meshes { ranges.push((index.len() as u32, m.index.len() as u32)); let base = verts.len() as u32; verts.extend_from_slice(&m.verts); index.extend(m.index.iter().map(|i| i + base)); }
        let init = |b: &[u8], usage| dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: b, usage });
        let vb = init(cast_slice(&verts), wgpu::BufferUsages::VERTEX);
        let ib = init(cast_slice(&index), wgpu::BufferUsages::INDEX);
        let mut grid = vec![];
        let grid_ranges = [32u32, 16, 8].map(|n| {
            let start = grid.len() as u32;
            let row = n + 3;
            for j in 0..n + 2 { for i in 0..n + 2 { let a = j * row + i; grid.extend_from_slice(&[a, a + row, a + 1, a + 1, a + row, a + row + 1]); } }
            // The same diagonal as in Ground::height, so that things stand exactly on the surface.
            for q in grid[start as usize..].chunks_exact_mut(6) { let (a, d) = (q[0], q[5]); let (b, c) = (a + 1, a + row); q.copy_from_slice(&[a, d, b, a, c, d]); }
            (start, grid.len() as u32 - start)
        });
        let grids = init(cast_slice(&grid), wgpu::BufferUsages::INDEX);

        let pipes = Self::pipes(&dev, &module, &world, &shade, quality.msaa);
        let sl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&screen)], immediate_size: 0 });
        let full = |fs: &str, fmt, blend| dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some(fs), layout: Some(&sl), vertex: wgpu::VertexState { module: &post, entry_point: Some("screen_vs"), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(), fragment: Some(wgpu::FragmentState { module: &post, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend, write_mask: wgpu::ColorWrites::ALL })] }), multiview_mask: None, cache: None });
        let plus = Some(wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent::REPLACE });
        let (bright, down, up, grade) = (full("bright_fs", HDR, None), full("down_fs", HDR, None), full("up_fs", HDR, plus), full("grade_fs", out_fmt, None));
        let (shadow, shadow_bind) = Self::shadow_map(&dev, &shade, quality.shadow.max(64));
        let (_, no_shadow) = Self::shadow_map(&dev, &shade, 16);
        let vtx = wgpu::BufferUsages::VERTEX;
        let ui = Board::new(&dev, out_fmt, &s_lin);
        let gpu = Gpu { ui, lines: false, flying: VecDeque::new(), pulse: Pulse::new(&dev), waste: false, trouble, name: format!("{} ({:?})", info.name, info.backend), inst: Grow::new(&dev, vtx), puffs: Grow::new(&dev, vtx), patches: Grow::new(&dev, vtx), water: Grow::new(&dev, vtx), casters: Grow::new(&dev, vtx), dev, queue, surf, out_fmt, quality, world, screen, shade, module, s_lin, s_rep, s_cmp, globals, noise: noise_v, wave, sheet, cloud, pipes, bright, down, up, grade, vb, ib, ranges, grids, grid_ranges, shadow, shadow_bind, no_shadow, land: None, targets: None };
        gpu.trouble()?;
        Ok(gpu)
    }

    fn shadow_map(dev: &wgpu::Device, layout: &wgpu::BindGroupLayout, side: u32) -> ([wgpu::TextureView; 2], wgpu::BindGroup) {
        let v = [side, side / 2].map(|s| dev.create_texture(&desc2(s, s, 1, 1, DEPTH, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)).create_view(&Default::default()));
        let b = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &[0, 1].map(|i| wgpu::BindGroupEntry { binding: i as u32, resource: wgpu::BindingResource::TextureView(&v[i]) }) });
        (v, b)
    }

    fn pipes(dev: &wgpu::Device, module: &wgpu::ShaderModule, world: &wgpu::BindGroupLayout, shade: &wgpu::BindGroupLayout, msaa: u32) -> Pipes {
        let main = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(world), Some(shade)], immediate_size: 0 });
        let cast = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(world)], immediate_size: 0 });
        let patch = wgpu::vertex_attr_array![0 => Uint32x4];
        let vert = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4, 3 => Snorm8x4];
        let inst = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Unorm8x4, 7 => Uint8x4, 8 => Unorm8x4];
        let puff = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
        let solid = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
        use wgpu::VertexStepMode::{Instance, Vertex as PerVertex};
        let lay = |stride: usize, step, attributes| Some(wgpu::VertexBufferLayout { array_stride: stride as u64, step_mode: step, attributes });
        let patches = [lay(16, Instance, &patch)];
        let things = [lay(size_of::<Vertex>(), PerVertex, &vert[..]), lay(size_of::<Inst>(), Instance, &inst[..])];
        let puffs = [lay(size_of::<Sprite>(), Instance, &puff[..])];
        let solids = [lay(size_of::<Solid>(), PerVertex, &solid[..])];
        let over = Some(wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent::OVER });
        let mk = |vs: &str, fs: Option<&str>, buffers: &[Option<wgpu::VertexBufferLayout>], blend, write: bool, cull: bool| {
            let shadow = fs.is_none();
            dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vs), layout: Some(if shadow { &cast } else { &main }), vertex: wgpu::VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                primitive: wgpu::PrimitiveState { cull_mode: cull.then_some(wgpu::Face::Back), ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(wgpu::CompareFunction::LessEqual), stencil: Default::default(), bias: if shadow { wgpu::DepthBiasState { constant: 2, slope_scale: 2.2, clamp: 0.01 } } else { Default::default() } }),
                multisample: wgpu::MultisampleState { count: if shadow { 1 } else { msaa }, ..Default::default() },
                fragment: fs.map(|f| wgpu::FragmentState { module, entry_point: Some(f), compilation_options: Default::default(), targets: match blend { 0 => &[Some(wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::ALL })], 1 => &[Some(wgpu::ColorTargetState { format: HDR, blend: Some(wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent::OVER }), write_mask: wgpu::ColorWrites::ALL })], _ => &[Some(wgpu::ColorTargetState { format: HDR, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] } }),
                multiview_mask: None, cache: None,
            })
        };
        let _ = over;
        Pipes { land: mk("land_vs", Some("land_fs"), &patches, 0, true, true), water: mk("water_vs", Some("water_fs"), &patches, 1, false, true), thing: mk("thing_vs", Some("thing_fs"), &things, 0, true, true), puff: mk("puff_vs", Some("puff_fs"), &puffs, 2, false, false), solid: mk("solid_vs", Some("solid_fs"), &solids, 0, true, false), land_shadow: mk("land_shadow", None, &patches, 0, true, false), thing_shadow: mk("thing_shadow", None, &things, 0, true, false) }
    }

    pub fn set_quality(&mut self, q: Quality) {
        if q == self.quality { return; }
        if q.msaa != self.quality.msaa { self.pipes = Self::pipes(&self.dev, &self.module, &self.world, &self.shade, q.msaa); }
        if q.shadow != self.quality.shadow { (self.shadow, self.shadow_bind) = Self::shadow_map(&self.dev, &self.shade, q.shadow.max(64)); }
        self.quality = q;
        self.targets = None;
    }
    pub fn resize(&mut self, w: u32, h: u32) { if let Some((s, c)) = &mut self.surf { c.width = w.max(1); c.height = h.max(1); s.configure(&self.dev, c); } }
    pub fn vsync(&mut self, on: bool) { if let Some((s, c)) = &mut self.surf { c.present_mode = if on { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync }; s.configure(&self.dev, c); } }

    fn new_land(&self, g: &Ground) -> Land {
        let (w, h) = (g.map.w as u32, g.map.h as u32);
        let t = |w: u32, h: u32, f| self.dev.create_texture(&desc2(w, h, 1, 1, f, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST));
        use wgpu::TextureFormat::{R32Float, Rg8Unorm, Rgba8Unorm};
        let (fw, fh) = (g.fw as u32, g.fh as u32);
        let l = (t(fw, fh, R32Float), t(fw, fh, HDR), t(fw, fh, Rgba8Unorm), [t(w, h, Rgba8Unorm), t(w, h, Rgba8Unorm), t(w, h, Rgba8Unorm)], t(w, h, Rgba8Unorm), t(w * ground::ROAD as u32, h * ground::ROAD as u32, Rg8Unorm), t(w, h, HDR), t(w, h, Rgba8Unorm));
        let v = |t: &wgpu::Texture| t.create_view(&Default::default());
        let views = [v(&l.0), v(&l.1), v(&l.2), v(&l.3[0]), v(&l.3[1]), v(&l.3[2]), v(&l.4), v(&l.5), v(&l.6), self.noise.clone(), self.wave.clone(), self.sheet.clone(), v(&l.7), v(&self.cloud)];
        let mut e = vec![wgpu::BindGroupEntry { binding: 0, resource: self.globals.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.s_lin) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.s_rep) }, wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.s_cmp) }];
        e.extend(views.iter().enumerate().map(|(i, v)| wgpu::BindGroupEntry { binding: i as u32 + 4, resource: wgpu::BindingResource::TextureView(v) }));
        let bind = self.dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.world, entries: &e });
        let solids = self.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: 64, usage: wgpu::BufferUsages::VERTEX, mapped_at_creation: false });
        Land { w, h, height: l.0, wet: l.1, norm: l.2, mats: l.3, cell: l.4, road: l.5, light: l.6, over: l.7, bind, solids, solid_n: 0, glow: 0 }
    }

    /// Sends changed pieces of the land to the card.
    pub fn sync(&mut self, g: &mut Ground, scene: &mut Scene, overlay: Option<&super::Overlay>) {
        // The card draws every field anew in every picture.
        if std::mem::take(&mut g.held) { g.whole = false; g.ripen(); }
        let (w, h) = (g.map.w as u32, g.map.h as u32);
        if self.land.as_ref().is_none_or(|l| (l.w, l.h) != (w, h)) { self.land = Some(self.new_land(g)); g.renew(); }
        let l = self.land.as_mut().unwrap();
        let q = &self.queue;
        let put = |t: &wgpu::Texture, x: u32, y: u32, w: u32, h: u32, bytes: u32, data: &[u8]| q.write_texture(wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All }, data, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bytes), rows_per_image: None }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        fn cut<T: Copy>(src: &[T], row: usize, x: usize, y: usize, w: usize, h: usize, out: &mut Vec<T>) { out.clear(); for j in y..y + h { out.extend_from_slice(&src[j * row + x..j * row + x + w]); } }
        let cols = g.cols();
        let whole = g.stale.len() * 3 > g.stamp.len();
        let wet16 = |s: &[[f32; 4]]| -> Vec<[u16; 4]> { s.iter().map(|v| v.map(half)).collect() };
        if whole {
            let (fw, fh) = (g.fw as u32, g.fh as u32);
            put(&l.height, 0, 0, fw, fh, 4, cast_slice(&g.fine)); put(&l.wet, 0, 0, fw, fh, 8, cast_slice(&wet16(&g.wet))); put(&l.norm, 0, 0, fw, fh, 4, cast_slice(&g.norm));
            for (t, m) in l.mats.iter().zip(&g.mats) { put(t, 0, 0, w, h, 4, cast_slice(m)); }
            put(&l.cell, 0, 0, w, h, 4, cast_slice(&g.cell)); put(&l.road, 0, 0, w * ground::ROAD as u32, h * ground::ROAD as u32, 2, cast_slice(&g.road));
        } else {
            let (mut a, mut b, mut c, mut d) = (vec![], vec![], vec![], vec![]);
            for &i in &g.stale {
                let (cx, cy) = (i as usize % cols * CHUNK, i as usize / cols * CHUNK);
                let (cw, ch) = (CHUNK.min(g.map.w - cx), CHUNK.min(g.map.h - cy));
                let (fx, fy, fw, fh) = (cx * 2, cy * 2, cw * 2 + 1, ch * 2 + 1);
                cut(&g.fine, g.fw, fx, fy, fw, fh, &mut a); put(&l.height, fx as u32, fy as u32, fw as u32, fh as u32, 4, cast_slice(&a));
                cut(&g.wet, g.fw, fx, fy, fw, fh, &mut b); put(&l.wet, fx as u32, fy as u32, fw as u32, fh as u32, 8, cast_slice(&wet16(&b)));
                cut(&g.norm, g.fw, fx, fy, fw, fh, &mut c); put(&l.norm, fx as u32, fy as u32, fw as u32, fh as u32, 4, cast_slice(&c));
                for (t, m) in l.mats.iter().zip(&g.mats) { cut(m, g.map.w, cx, cy, cw, ch, &mut c); put(t, cx as u32, cy as u32, cw as u32, ch as u32, 4, cast_slice(&c)); }
                cut(&g.cell, g.map.w, cx, cy, cw, ch, &mut c); put(&l.cell, cx as u32, cy as u32, cw as u32, ch as u32, 4, cast_slice(&c));
                let r = ground::ROAD;
                cut(&g.road, g.map.w * r, cx * r, cy * r, cw * r, ch * r, &mut d); put(&l.road, (cx * r) as u32, (cy * r) as u32, (cw * r) as u32, (ch * r) as u32, 2, cast_slice(&d));
            }
        }
        if !g.stale.is_empty() {
            let s = cabinet::build(g);
            l.solid_n = s.len() as u32;
            l.solids = filled(&self.dev, q, cast_slice(&s), wgpu::BufferUsages::VERTEX);
        }
        g.fresh();
        if scene.lamps.light.len() == (w * h) as usize {
            for [x0, y0, x1, y1] in scene.lamps.news(l.glow) {
                let d: Vec<[u16; 4]> = (y0..y1).flat_map(|y| &scene.lamps.light[y * w as usize + x0..y * w as usize + x1]).map(|v| [half(v[0]), half(v[1]), half(v[2]), 0]).collect();
                put(&l.light, x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32, 8, cast_slice(&d));
            }
            l.glow = scene.lamps.count();
        }
        if let Some(o) = overlay { put(&l.over, 0, 0, w, h, 4, cast_slice(&o.px)); self.lines = o.lines; }
        if scene.cloud.len() == (CLOUD * CLOUD) as usize { put(&self.cloud, 0, 0, CLOUD, CLOUD, 1, &scene.cloud); }
    }

    fn make_targets(&self, size: (u32, u32)) -> Targets {
        let q = self.quality;
        let inner = (((size.0 as f32 * q.scale) as u32).max(16), ((size.1 as f32 * q.scale) as u32).max(16));
        let view = |w: u32, h: u32, samples: u32, f, usage| self.dev.create_texture(&desc2(w, h, 1, samples, f, usage)).create_view(&Default::default());
        let (att, tex) = (wgpu::TextureUsages::RENDER_ATTACHMENT, wgpu::TextureUsages::TEXTURE_BINDING);
        let hdr = view(inner.0, inner.1, 1, HDR, att | tex);
        let colour = (q.msaa > 1).then(|| view(inner.0, inner.1, q.msaa, HDR, att));
        let depth = view(inner.0, inner.1, q.msaa, DEPTH, att);
        let mut bloom = vec![];
        let mut dims = vec![];
        let (mut w, mut h) = inner;
        for _ in 0..if q.bloom { 6 } else { 1 } { (w, h) = ((w / 2).max(2), (h / 2).max(2)); bloom.push(view(w, h, 1, HDR, att | tex)); dims.push((w, h)); }
        let look = |w: u32, h: u32| Look { texel: [1.0 / w as f32, 1.0 / h as f32, 0.16, 0.42], grade: [0.42, 1.10, 0.22, 0.0] };
        let mut looks = vec![];
        let mut binds = vec![];
        let mut bind = |src: &wgpu::TextureView, add: &wgpu::TextureView, d: (u32, u32)| {
            let u = filled(&self.dev, &self.queue, bytemuck::bytes_of(&look(d.0, d.1)), wgpu::BufferUsages::UNIFORM);
            binds.push(self.dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.screen, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(src) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.s_lin) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(add) }, wgpu::BindGroupEntry { binding: 3, resource: u.as_entire_binding() }] }));
            looks.push(u);
        };
        // 0: grade, 1: bright, 2..: down, then up.
        bind(&hdr, &bloom[0], inner);
        if q.bloom {
            bind(&hdr, &self.noise, inner);
            for i in 0..bloom.len() - 1 { bind(&bloom[i], &self.noise, dims[i]); }
            for i in (1..bloom.len()).rev() { bind(&bloom[i], &self.noise, dims[i]); }
        }
        let out = self.dev.create_texture(&desc2(size.0, size.1, 1, 1, self.out_fmt, att | wgpu::TextureUsages::COPY_SRC));
        Targets { size, inner, msaa: q.msaa, colour, depth, hdr, bloom, binds, looks, out }
    }

    /// Waits until the card has finished the picture before last. Without that a slow card collects a queue of old pictures:
    /// the player sees what happened long ago, and every one of them takes memory.
    pub fn ready(&mut self) {
        while self.flying.len() > 1 { let _ = self.dev.poll(wgpu::PollType::Wait { submission_index: self.flying.pop_front(), timeout: Some(Duration::from_secs(5)) }); }
        self.hear();
    }
    /// Notices pictures that never came to be.
    fn hear(&self) { if !self.pulse.sound() { self.trouble.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert("the card threw a picture away".into()); } }
    fn send(&mut self, mut enc: wgpu::CommandEncoder) {
        let beat = self.pulse.beat(&self.queue, &mut enc);
        let done = enc.finish();
        if std::mem::take(&mut self.waste) { drop(done); } else { self.flying.extend(self.queue.submit([done])); }
        self.pulse.listen(beat);
    }
    /// Takes the card away, as a driver does that starts anew.
    pub fn lose(&self) { self.dev.destroy(); }
    /// Lets the next picture get lost without a word, as Metal does.
    pub fn waste(&mut self) { self.waste = true; }
    fn trouble(&self) -> Result<(), String> { match self.trouble.lock().unwrap_or_else(|e| e.into_inner()).take() { Some(e) => Err(e.lines().next().unwrap_or_default().to_string()), None => Ok(()) } }

    /// Draws one picture and tells whether it was made at all: a window may have no room for it yet. `veil` is the strength of the map laid over the land; without a `world` only the
    /// interface is drawn. Without a window, or when `snap` asks for
    /// it (with or without the interface), the picture also stays in memory for [`Gpu::pixels`].
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, size: (u32, u32), g: &Ground, scene: &Scene, lib: &Library, env: &Env, view: &View, zoom: f32, veil: f32, world: bool, mut ui: Option<&mut Paint>, snap: Option<bool>) -> Result<bool, String> {
        self.trouble()?;
        if let Some(p) = &mut ui { self.ui.load(&self.dev, &self.queue, p, size); }
        if self.targets.as_ref().is_none_or(|t| t.size != size || t.msaa != self.quality.msaa) { self.targets = Some(self.make_targets(size)); }
        let frame = match &self.surf {
            None => None,
            Some((s, c)) => match s.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => None,
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => { s.configure(&self.dev, c); None }
                wgpu::CurrentSurfaceTexture::Validation => { self.trouble()?; return Err("the surface was rejected".into()); }
            },
        };
        // A picture to keep needs no window.
        if frame.is_none() && self.surf.is_some() && snap.is_none() { return self.trouble().map(|()| false); }
        let t = self.targets.as_ref().unwrap();
        let mut outs = vec![];
        if let Some(f) = &frame { outs.push((f.texture.create_view(&Default::default()), true)); }
        if frame.is_none() || snap.is_some() { outs.push((t.out.create_view(&Default::default()), snap.unwrap_or(true))); }
        let Some(land) = self.land.as_ref().filter(|_| world) else {
            // Nothing on the table yet: only the interface.
            let mut enc = self.dev.create_command_encoder(&Default::default());
            for (out, with_ui) in &outs {
                drop(enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("empty"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.039, g: 0.027, b: 0.024, a: 1.0 }), store: wgpu::StoreOp::Store } })], ..Default::default() }));
                if *with_ui && ui.is_some() { self.ui.draw(&mut enc, out); }
            }
            self.send(enc);
            if let Some(f) = frame { self.queue.present(f); }
            return self.trouble().map(|()| true);
        };

        // Area that receives detailed shadows: what the camera sees of the ground.
        let (mw, mh) = (g.map.w as f32, g.map.h as f32);
        let (mut lo, mut hi) = (Vec3::splat(1e9), Vec3::splat(-1e9));
        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5), (0.0, 0.5), (1.0, 0.5)] {
            let d = view.ray(vec2(x, y) * view.size);
            let k = if d.y < -0.05 { (view.eye.y / -d.y).min(view.far) } else { view.far };
            let p = view.eye + d * k;
            let p = vec3(p.x.clamp(0.0, mw), 0.0, p.z.clamp(0.0, mh));
            lo = lo.min(p); hi = hi.max(p);
        }
        let r = ((hi - lo).length() * 0.5 + 4.0).min(mw.hypot(mh) * 0.5);
        let shadows = self.quality.shadow > 0 && env.sun_col.max_element() > 0.05;
        let (lvp, deep) = env.light_view((lo + hi) * 0.5, r, self.quality.shadow.max(1) as f32);
        // Shadows of hills: how wide their edge gets with the distance, how the level ground leans in the sun's picture, and
        // from where on a hill counts as far (eight cells).
        let ridge = [0.014 * deep / (2.0 * r), -2.0 * r * vec2(env.sun.x, env.sun.z).length() / (env.sun.y.max(0.05) * deep), 8.0 / deep];
        let m4 = |m: Mat4| m.to_cols_array_2d();
        let v4 = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let upx = 1.0 / view.px(vec3(view.eye.x, 0.0, view.eye.z) + vec3(view.fwd.x, 0.0, view.fwd.z) * (view.eye.y / -view.fwd.y));
        let glob = Globals {
            vp: m4(view.vp), inv: m4(view.inv), lvp: m4(lvp), eye: v4(view.eye, env.time), right: v4(view.right, env.night), up: v4(view.up, env.heat), fwd: v4(view.fwd, zoom), sun: v4(env.sun, env.autumn()), sun_col: v4(env.sun_col, env.bare()), sky: v4(env.sky, env.dawn(zoom)), low: v4(env.low, upx), fog: v4(env.fog, env.air(zoom)),
            map: [mw, mh, 1.0 / mw, 1.0 / mh], wind: [env.wind.x, env.wind.y, env.drift.x, env.drift.y], veil: [veil, ridge[0], ridge[1], ridge[2]], opts: [shadows as u8 as f32, 2.0 * r / self.quality.shadow.max(1) as f32, self.quality.detail, smooth(5.2, 3.0, 1.0 / upx)], over: [self.lines as u8 as f32, 0.0, 0.0, 0.0], pal: ground::palette(env.season, env.warm),
        };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&glob));
        self.queue.write_buffer(&t.looks[0], 0, bytemuck::bytes_of(&Look { texel: [1.0 / t.inner.0 as f32, 1.0 / t.inner.1 as f32, if self.quality.bloom { 0.16 } else { 0.0 }, 0.42], grade: [0.37, 1.00, 0.18, (env.time * 7.13).fract() * 100.0] }));

        // Pieces of terrain by level of detail.
        let mut sets: [Vec<[u32; 4]>; 3] = Default::default();
        let mut wets: [Vec<[u32; 4]>; 3] = Default::default();
        let mut cast: [Vec<[u32; 4]>; 3] = Default::default();
        let cols = g.cols();
        for i in 0..g.stamp.len() {
            let (cx, cy) = (i % cols * CHUNK, i / cols * CHUNK);
            let mid = vec2(cx as f32 + 8.0, cy as f32 + 8.0);
            let p = vec3(mid.x, g.height(mid), mid.y);
            let px = view.px(p);
            let lod = if px > 15.0 { 0 } else if px > 1.2 { 1 } else { 2 };
            let k = [(cx * 2) as u32, (cy * 2) as u32, 1 << lod, 32 >> lod];
            if shadows { cast[2.min(lod + 1)].push([k[0], k[1], 1 << 2.min(lod + 1), 32 >> 2.min(lod + 1)]); }
            if !view.sees(p, 17.0) { continue; }
            sets[lod].push(k);
            if self.quality.detail >= 0.0 && wet_chunk(g, cx, cy) { wets[lod].push(k); }
        }
        let flat = |s: &[Vec<[u32; 4]>; 3]| -> (Vec<[u32; 4]>, [std::ops::Range<u32>; 3]) { let mut v = vec![]; let r = std::array::from_fn(|i| { let a = v.len() as u32; v.extend_from_slice(&s[i]); a..v.len() as u32 }); (v, r) };
        let ((pl, plr), (pw, pwr), (pc, pcr)) = (flat(&sets), flat(&wets), flat(&cast));
        self.patches.fill(&self.dev, &self.queue, cast_slice(&pl));
        self.water.fill(&self.dev, &self.queue, cast_slice(&pw));
        self.casters.fill(&self.dev, &self.queue, cast_slice(&pc));

        let mut all: Vec<Inst> = Vec::with_capacity(scene.lists.iter().map(Vec::len).sum());
        let mut batches: Vec<(usize, std::ops::Range<u32>)> = vec![];
        for (i, l) in scene.lists.iter().enumerate() { if !l.is_empty() && self.ranges[i].1 > 0 { let a = all.len() as u32; all.extend_from_slice(l); batches.push((i, a..all.len() as u32)); } }
        self.inst.fill(&self.dev, &self.queue, cast_slice(&all));
        let mut order: Vec<(f32, u32)> = scene.sprites.iter().enumerate().map(|(i, s)| ((Vec3::from_array(s.pos) - view.eye).dot(view.fwd), i as u32)).collect();
        order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let puffs: Vec<Sprite> = order.iter().map(|o| scene.sprites[o.1 as usize]).collect();
        self.puffs.fill(&self.dev, &self.queue, cast_slice(&puffs));

        let mut enc = self.dev.create_command_encoder(&Default::default());
        let grid = |p: &mut wgpu::RenderPass, buf: &wgpu::Buffer, r: &[std::ops::Range<u32>; 3]| { p.set_index_buffer(self.grids.slice(..), wgpu::IndexFormat::Uint32); for k in 0..3 { if !r[k].is_empty() { let (a, n) = self.grid_ranges[k]; p.set_vertex_buffer(0, buf.slice(r[k].start as u64 * size_of::<[u32; 4]>() as u64..)); p.draw_indexed(a..a + n, 0, 0..r[k].len() as u32); } } };
        let things = |p: &mut wgpu::RenderPass, shadow: bool| { if batches.is_empty() { return; } p.set_vertex_buffer(0, self.vb.slice(..)); p.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32); for (i, r) in &batches { if shadow && (*i >= lib.tuft(0) && *i <= lib.tuft(4) || *i == lib.misc(Misc::Plinth)) { continue; } let (a, n) = self.ranges[*i]; p.set_vertex_buffer(1, self.inst.buf.slice(r.start as u64 * size_of::<Inst>() as u64..)); p.draw_indexed(a..a + n, 0, 0..r.len() as u32); } };
        if shadows {
            for (k, view) in self.shadow.iter().enumerate() {
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("shadow"), color_attachments: &[], depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }), ..Default::default() });
                p.set_bind_group(0, &land.bind, &[]);
                if k == 0 { p.set_pipeline(&self.pipes.thing_shadow); things(&mut p, true); } else { p.set_pipeline(&self.pipes.land_shadow); grid(&mut p, &self.casters.buf, &pcr); }
            }
        }
        {
            let (tv, resolve) = match &t.colour { Some(c) => (c, Some(&t.hdr)), None => (&t.hdr, None) };
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("world"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: tv, depth_slice: None, resolve_target: resolve, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.004, g: 0.003, b: 0.0025, a: 1.0 }), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }), ..Default::default() });
            p.set_bind_group(0, &land.bind, &[]);
            p.set_bind_group(1, if shadows { &self.shadow_bind } else { &self.no_shadow }, &[]);
            p.set_pipeline(&self.pipes.thing);
            things(&mut p, false);
            p.set_pipeline(&self.pipes.land);
            grid(&mut p, &self.patches.buf, &plr);
            if land.solid_n > 0 { p.set_pipeline(&self.pipes.solid); p.set_vertex_buffer(0, land.solids.slice(..)); p.draw(0..land.solid_n, 0..1); }
            p.set_pipeline(&self.pipes.water);
            grid(&mut p, &self.water.buf, &pwr);
            if !puffs.is_empty() { p.set_pipeline(&self.pipes.puff); p.set_vertex_buffer(0, self.puffs.buf.slice(..)); p.draw(0..6, 0..puffs.len() as u32); }
        }
        let mut full = |view: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bind: &wgpu::BindGroup, keep: bool| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("post"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: if keep { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) }, store: wgpu::StoreOp::Store } })], ..Default::default() });
            p.set_pipeline(pipe); p.set_bind_group(0, bind, &[]); p.draw(0..3, 0..1);
        };
        if self.quality.bloom {
            let n = t.bloom.len();
            full(&t.bloom[0], &self.bright, &t.binds[1], false);
            for i in 1..n { full(&t.bloom[i], &self.down, &t.binds[1 + i], false); }
            for i in (0..n - 1).rev() { full(&t.bloom[i], &self.up, &t.binds[n + (n - 1 - i)], true); }
        }
        for (out, _) in &outs { full(out, &self.grade, &t.binds[0], false); }
        if ui.is_some() { for (out, _) in outs.iter().filter(|o| o.1) { self.ui.draw(&mut enc, out); } }
        self.send(enc);
        if let Some(f) = frame { self.queue.present(f); }
        self.trouble().map(|()| true)
    }

    /// Reads the last off-screen picture back as RGBA.
    pub fn pixels(&mut self) -> Result<Vec<u8>, String> {
        let Some(t) = &self.targets else { return Ok(vec![]) };
        let (w, h) = t.size;
        let row = (w * 4).next_multiple_of(256);
        let b = self.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.dev.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(t.out.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &b, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        self.send(e);
        b.map_async(wgpu::MapMode::Read, .., |_| {});
        let _ = self.dev.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        self.hear();
        self.trouble()?;
        let Ok(d) = b.get_mapped_range(..) else { return Err("the picture cannot be read back".into()) };
        let mut o = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h { o.extend_from_slice(&d[(y * row) as usize..(y * row + w * 4) as usize]); }
        if self.out_fmt == wgpu::TextureFormat::Bgra8Unorm { for p in o.chunks_exact_mut(4) { p.swap(0, 2); } }
        Ok(o)
    }
}

fn wet_chunk(g: &Ground, cx: usize, cy: usize) -> bool {
    for j in (cy * 2..=(cy + CHUNK) * 2).step_by(2) { let row = j.min(g.fh - 1) * g.fw; for i in (cx * 2..=(cx + CHUNK) * 2).step_by(2) { if g.wet[row + i.min(g.fw - 1)][1] > -0.3 { return true; } } }
    false
}
fn desc2(w: u32, h: u32, mips: u32, samples: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: mips, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[], texture_binding_view_dimension: None }
}

/// Draws the interface over the finished picture.
struct Board { pipe: wgpu::RenderPipeline, layout: wgpu::BindGroupLayout, bind: Option<wgpu::BindGroup>, size: wgpu::Buffer, masks: Option<wgpu::Texture>, images: Option<wgpu::Texture>, lin: wgpu::Sampler, quads: Grow, n: u32 }
impl Board {
    fn new(dev: &wgpu::Device, format: wgpu::TextureFormat, lin: &wgpu::Sampler) -> Board {
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ui"), source: wgpu::ShaderSource::Wgsl(include_str!("wgsl/ui.wgsl").into()) });
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let tex = |b: u32| wgpu::BindGroupLayoutEntry { binding: b, visibility: vf, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: vf, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }, tex(1), tex(2), wgpu::BindGroupLayoutEntry { binding: 3, visibility: vf, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None }] });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4, 3 => Unorm8x4, 4 => Float32x4, 5 => Float32x4];
        let pipe = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("ui_vs"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Quad>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs })] },
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("ui_fs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None, cache: None,
        });
        let size = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Board { pipe, layout, bind: None, size, masks: None, images: None, lin: lin.clone(), quads: Grow::new(dev, wgpu::BufferUsages::VERTEX), n: 0 }
    }
    fn load(&mut self, dev: &wgpu::Device, q: &wgpu::Queue, p: &mut Paint, size: (u32, u32)) {
        for (at, atlas, format) in [(&mut self.masks, &mut p.masks, wgpu::TextureFormat::R8Unorm), (&mut self.images, &mut p.images, wgpu::TextureFormat::Rgba8Unorm)] {
            let side = atlas.side as u32;
            let t = at.get_or_insert_with(|| { atlas.dirty = Some((0, atlas.side)); dev.create_texture(&desc2(side, side, 1, 1, format, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)) });
            if let Some((a, b)) = atlas.dirty.take() {
                let row = atlas.side * atlas.deep;
                q.write_texture(wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: 0, y: a as u32, z: 0 }, ..t.as_image_copy() }, &atlas.px[a * row..b * row], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row as u32), rows_per_image: None }, wgpu::Extent3d { width: side, height: (b - a) as u32, depth_or_array_layers: 1 });
            }
        }
        if self.bind.is_none() {
            let v = |t: &Option<wgpu::Texture>| t.as_ref().unwrap().create_view(&Default::default());
            self.bind = Some(dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.size.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&v(&self.masks)) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&v(&self.images)) }, wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.lin) }] }));
        }
        q.write_buffer(&self.size, 0, cast_slice(&[size.0 as f32, size.1 as f32, 0.0, 0.0]));
        self.quads.fill(dev, q, cast_slice(&p.list));
        self.n = p.list.len() as u32;
    }
    fn draw(&self, enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        let Some(bind) = &self.bind else { return };
        if self.n == 0 { return; }
        let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("ui"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })], ..Default::default() });
        p.set_pipeline(&self.pipe);
        p.set_bind_group(0, bind, &[]);
        p.set_vertex_buffer(0, self.quads.buf.slice(..));
        p.draw(0..6, 0..self.n);
    }
}
