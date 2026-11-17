//! The 360 view as an iced shader primitive: one pass of `shader.wgsl` over
//! the widget's rectangle, sharing iced's wgpu device. `Pipeline` doesn't
//! need iced: `render.rs` drives it on a device of its own for export.
//!
//! Through a crossfade between cuts both cuts are drawn, each into a
//! picture of its own (a layer each, keeping its own uniforms and
//! pictures, so neither re-uploads while both play), and the transition's
//! pass (`transition.wgsl`, its CPU twin `transition::colour`) mixes them
//! into the view: its look sees both whole pictures, as the export's does.
//!
//! The overlays then go on top, each a turned quad of its picture
//! (`overlay.wgsl`), blended premultiplied.

use super::source::{Frame, Layout};
use crate::hdr::Hdr;
use crate::align::{Aligner, CELLS_ALPHA, CELLS_PHI, Field, Strips};
use crate::exposure::{self, BINS, FADE_FROM, FADE_TO, Gains, Seam};
use crate::grade::Grade;
use crate::overlay::Picture;
use crate::stitch::{Lens, M3};
use crate::view::Camera;
use bytemuck::{Pod, Zeroable};
use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::Rectangle;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub const RS_STEPS_MAX: usize = 33;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LensU {
    r: [[f32; 4]; 3],
    k: [f32; 4],
    k5p: [f32; 4],
    fc: [f32; 4],
    a0: [f32; 4],
    a1: [f32; 4],
    lim: [f32; 4],
    calib: [f32; 4],
}

/// `overlay.wgsl`'s uniforms.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OverlayU {
    frame: [f32; 4],
    target: [f32; 4],
    quad: [f32; 4],
    turn: [f32; 4],
    grade: [[f32; 4]; 5],
    show: [f32; 4],
    /// Its blend (`layers::Blend`: 0 normal, 1 screen, 2 black clear).
    mode: [f32; 4],
}

/// An overlay picture to draw over the view: where, graded how, and how far
/// faded to black with the edit.
#[derive(Clone)]
pub struct OverlayDraw {
    /// Tells pictures apart, so each is uploaded once.
    pub id: u64,
    pub picture: Arc<Picture>,
    pub spot: crate::overlay::Spot,
    pub grade: Grade,
    pub black: f64,
    /// Its style look (gap 87, step 2d) at its own time.
    pub style: Option<(crate::transition::Spec, f32)>,
    pub blend: crate::layers::Blend,
}

/// An overlay's picture with its style over it: the style pass's
/// picture, its uniforms and what it reads.
struct StyledSlot {
    plane: Plane,
    uniforms: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

/// One overlay drawn: its uniforms and picture.
struct OverlaySlot {
    uniforms: wgpu::Buffer,
    texture: Plane,
    /// Its letters' order (`Picture::order`); 1×1 for a picture.
    order: Plane,
    /// Its picture under its style, drawn by the style pass first.
    styled: Option<StyledSlot>,
    bind_group: wgpu::BindGroup,
    picture: u64,
    /// Screen goes through its own pipeline (its blend state).
    screen: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    user: [[f32; 4]; 3],
    screen: [f32; 4],
    misc: [f32; 4],
    lenses: [LensU; 2],
    views: [[f32; 4]; RS_STEPS_MAX * 3],
    /// Exposure seam basis rows; .w of the first two are the fade angles.
    seam: [[f32; 4]; 3],
    gains: [[f32; 4]; BINS * 2],
    /// Seam alignment shifts, four cells per vector.
    field: [[f32; 4]; CELLS_PHI * CELLS_ALPHA / 4],
    /// Disagreement cut strength per azimuth bin, four per vector.
    cut: [[f32; 4]; CELLS_PHI / 4],
    /// Colour effects (`Grade::uniforms`).
    grade: [[f32; 4]; 5],
    /// An ordinary video: 1 if it is one, its picture's width over height, 1 if
    /// it came as 10-bit, its HDR (`Hdr::code`).
    flat: [f32; 4],
    /// Its crop (`view::Crop`): centre x, y, half height, roll.
    crop: [f32; 4],
    /// 1 to dither the picture's last rounding to 8 bits, then the frame's
    /// number for the noise (`Pipeline::dither`).
    dither: [f32; 4],
    /// The LUT before the effects (`lut.rs`): (1 if on, strength, size, 0),
    /// its domain's low and high ends.
    lut: [[f32; 4]; 3],
}

/// Numbers rigs and frames so each is uploaded once however often it is drawn.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A clip's lens geometry; the pipeline rebuilds its masks only when another
/// clip is opened.
pub struct Rig {
    id: u64,
    pub lenses: Vec<Lens>,
    pub tracks: Vec<u32>,
    pub seam: Option<Seam>,
    pub aligner: Option<Aligner>,
    /// Places the seam for the shader's blend whatever corrections are on.
    ring: Option<crate::ring::Ring>,
    /// An ordinary video: no lenses, its one picture cropped as the camera
    /// says.
    pub flat: bool,
    /// An ordinary video in HDR, brought down to SDR in the shader.
    pub hdr: Hdr,
}

impl Rig {
    /// `exposure`: match the lenses' exposure at the seam. Off by default
    /// (2026-10-12): where the sun veils one lens it brightened the clean one
    /// to meet it, dulling its side, and without it both test clips looked
    /// better and close to DJI Studio's.
    pub fn new(lenses: Vec<Lens>, tracks: Vec<u32>, exposure: bool) -> Self {
        let seam = if exposure { Seam::new(&lenses) } else { None };
        let (aligner, ring) = (Aligner::new(&lenses), crate::ring::Ring::new(&lenses));
        Rig { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), lenses, tracks, seam, aligner, ring, flat: false, hdr: Hdr::None }
    }

    /// An ordinary video's: its picture track and nothing to stitch.
    pub fn flat(track: u32, hdr: Hdr) -> Self {
        Rig { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), lenses: Vec::new(), tracks: vec![track], seam: None, aligner: None, ring: None, flat: true, hdr }
    }
}

/// Per-frame seam corrections: exposure matching and close-subject alignment.
#[derive(Clone, Default)]
pub struct SeamFix {
    pub gains: Gains,
    pub field: Field,
}

/// What `SeamFix::follow` reads off a frame before matching it against the
/// last: split out so export can sample one frame while matching the one
/// before (14 and 17 ms a frame at 3840²).
pub struct SeamSample {
    gains: Option<Gains>,
    strips: Option<Strips>,
}

impl SeamSample {
    pub fn new(rig: &Rig, frame: &Frame) -> Self {
        let rgb = |i: usize, u: f64, v: f64| frame.rgb_at(&rig.lenses[i], rig.tracks[rig.lenses[i].input], u, v);
        SeamSample {
            gains: rig.seam.as_ref().map(|seam| seam.measure(rgb)),
            strips: rig.aligner.as_ref().map(|aligner| aligner.strips(|i, u, v| rgb(i, u, v).map(|c| c.iter().sum::<f64>() / 3.0))),
        }
    }
}

impl SeamFix {
    /// Measures `frame`'s seam. When it follows on from the last frame
    /// (`continuous`) the corrections ease towards it, else they jump.
    pub fn follow(&mut self, rig: &Rig, frame: &Frame, continuous: bool) {
        self.apply(rig, SeamSample::new(rig, frame), continuous);
    }

    pub fn apply(&mut self, rig: &Rig, sample: SeamSample, continuous: bool) {
        if let Some(now) = sample.gains {
            if continuous {
                self.gains.ease(&now, exposure::EASE);
            } else {
                self.gains = now;
            }
        }
        if let (Some(aligner), Some(strips)) = (&rig.aligner, sample.strips) {
            let now = aligner.measure(&strips, continuous.then_some(&self.field));
            if continuous {
                self.field.ease(&now, crate::align::EASE);
            } else {
                self.field = now;
            }
        }
    }
}

/// A decoded frame as handed to the view, with its seam corrections.
pub struct Shown {
    id: u64,
    frame: Frame,
    fix: SeamFix,
}

impl Shown {
    pub fn new(frame: Frame, fix: SeamFix) -> Self {
        Shown { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), frame, fix }
    }

    pub fn frame(&self) -> &Frame {
        &self.frame
    }
}

/// Everything one draw needs; rebuilt by the view on every redraw.
pub struct Primitive {
    pub rig: Arc<Rig>,
    pub shown: Arc<Shown>,
    /// The user's free look.
    pub camera: Camera,
    /// rig_from_view at instants spread over the readout.
    pub rig_from_view: Vec<M3>,
    /// Through a crossfade: the next cut, drawn over this one.
    pub incoming: Option<Incoming>,
    /// Otherwise an edge look on the cut (`Cut::edge_at`): it, and how much.
    pub edge: Option<(crate::transition::Spec, f32)>,
    /// The cut's style look (`Cut::style`) at its clip time.
    pub style: Option<(crate::transition::Spec, f32)>,
    /// The overlays showing, lowest first.
    pub overlays: Vec<OverlayDraw>,
    /// The scopes, while they show: fed the cut's picture (gap 69).
    pub scope: Option<Scope>,
}

/// The scopes' feed (gap 69): the latest measure of the cut's picture,
/// and when one was last asked for.
#[derive(Default)]
pub struct ScopeFeed {
    pub latest: Option<Arc<crate::scopes::Scopes>>,
    /// The waveform drawn from `latest`, made once by the panel.
    pub waveform: Option<iced::widget::image::Handle>,
    asked: Option<std::time::Instant>,
    /// The screen's pictures are of a kind the scopes can't read.
    pub unreadable: bool,
}

pub type Scope = Arc<std::sync::Mutex<ScopeFeed>>;

impl ScopeFeed {
    /// Whether a picture is due at `now` (none yet, or `SCOPE_EVERY` since
    /// the last); if so, asked. Not asked for `SCOPE_STALE`, the scopes were
    /// closed: what they hold is of another picture, dropped (audit A13).
    fn ask(&mut self, now: std::time::Instant) -> bool {
        let since = self.asked.map(|t| now.saturating_duration_since(t));
        if since.is_some_and(|d| d >= SCOPE_STALE) {
            (self.latest, self.waveform) = (None, None);
        }
        let due = since.is_none_or(|d| d >= SCOPE_EVERY);
        if due {
            self.asked = Some(now);
        }
        due
    }
}

/// How often the scopes take a picture.
const SCOPE_EVERY: std::time::Duration = std::time::Duration::from_millis(250);
/// Not asked for this long, the scopes were closed.
const SCOPE_STALE: std::time::Duration = std::time::Duration::from_secs(2);

/// The scopes' readback: idle, copied this frame (mapped next, once the
/// copy is submitted), or being mapped (`MAP_*`).
#[derive(Default)]
enum ScopeRead {
    #[default]
    Idle,
    Copied,
    Mapping(Arc<std::sync::atomic::AtomicU8>),
}

/// Whether the scopes read a picture of `format` blue first; none for one
/// they can't read (they count 8-bit pixels of 4 bytes: a deeper screen's
/// format leaves them empty, audit A15).
fn scope_order(format: wgpu::TextureFormat) -> Option<bool> {
    use wgpu::TextureFormat as F;
    match format {
        F::Rgba8Unorm | F::Rgba8UnormSrgb => Some(false),
        F::Bgra8Unorm | F::Bgra8UnormSrgb => Some(true),
        _ => None,
    }
}

/// A mapping's state: waiting, done, failed (back to idle: audit A13).
const MAP_WAITING: u8 = 0;
const MAP_DONE: u8 = 1;
const MAP_FAILED: u8 = 2;

/// Where the scopes read the cut's picture back: the buffer, the
/// picture's size and its rows' bytes.
struct ScopeBuffer {
    buffer: wgpu::Buffer,
    size: (u32, u32),
    row: u32,
}

/// The cut crossfading in: its own picture and framing, how far in it is
/// (0..1), and its transition (`Cut::transition_spec`).
#[derive(Clone)]
pub struct Incoming {
    pub rig: Arc<Rig>,
    pub shown: Arc<Shown>,
    pub camera: Camera,
    pub rig_from_view: Vec<M3>,
    pub mix: f32,
    pub transition: crate::transition::Spec,
    /// Its own style at its clip time.
    pub style: Option<(crate::transition::Spec, f32)>,
}

impl std::fmt::Debug for Primitive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Primitive").field("rig", &self.rig.id).finish_non_exhaustive()
    }
}

struct Plane {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

pub struct Pipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    srgb: bool,
    format: wgpu::TextureFormat,
    /// The cut shown, and the one crossfading in.
    layers: [Layer; 2],
    /// The transition's pass, and how many layers it mixes now: 2 through
    /// a join, 1 on an edge look (gap 25b) or a style alone, 0 none (the
    /// cut drawn straight); which of them have a style over them first.
    transition: Transition,
    mixing: usize,
    styled: [bool; 2],
    overlay: wgpu::RenderPipeline,
    /// The same for screen-blended overlays.
    overlay_screen: wgpu::RenderPipeline,
    overlay_layout: wgpu::BindGroupLayout,
    /// Kept between frames; the first `overlays` are drawn.
    overlay_slots: Vec<OverlaySlot>,
    overlays: usize,
    /// Dither the picture into its 8-bit target, with noise for this frame
    /// number: an export's. A smooth sky came out in steps of one level
    /// once rounded to 8 bits, however finely it was decoded and graded.
    /// The player's target is the screen's, sRGB-encoded by the GPU after
    /// the shader, so it isn't dithered there.
    pub dither: Option<u32>,
    /// The scopes' readback (gap 69); a picture taken this frame.
    scope_buffer: Option<ScopeBuffer>,
    scope_read: std::sync::Mutex<ScopeRead>,
    scope_tap: bool,
}

/// One picture's resources: uniforms, textures and what they hold.
struct Layer {
    uniforms: wgpu::Buffer,
    /// Per texture slot: Y plane, UV plane.
    slots: [(Plane, Plane); 2],
    /// The same for a 10-bit (P010) picture: 16-bit integer planes, read by
    /// hand in the shader (`deep_y`), as the filterable 16-bit formats need a
    /// device feature iced doesn't ask for.
    deep: [(Plane, Plane); 2],
    masks: [Plane; 2],
    /// The LUT as a 3D texture, and which loaded one (`lut::shared`) it is.
    lut: Plane,
    lut_id: Option<usize>,
    bind_group: wgpu::BindGroup,
    lens_u: [LensU; 2],
    rig_id: u64,
    shown_id: u64,
}

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        Pipeline::create(device, format)
    }
}

impl Pipeline {
    pub fn create(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("stitch"),
            source: wgpu::ShaderSource::Wgsl(concat!(include_str!("shader.wgsl"), include_str!("grade.wgsl")).into()),
        });
        let layout = stitch_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let make = |blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("stitch"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview: None,
                cache: None,
            })
        };
        let pipeline = make(None);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let layers = [0, 1].map(|_| {
            let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("uniforms"),
                size: std::mem::size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let slots = [0, 1].map(|_| (plane(device, 2, 2, wgpu::TextureFormat::R8Unorm), plane(device, 1, 1, wgpu::TextureFormat::Rg8Unorm)));
            let deep = [0, 1].map(|_| deep_planes(device, 2, 2));
            let masks = [0, 1].map(|_| plane(device, 1, 1, wgpu::TextureFormat::R8Unorm));
            let lut = lut_texture(device, 2);
            let bind_group = bind(device, &layout, &uniforms, &sampler, &slots, &deep, &masks, &lut);
            Layer { uniforms, slots, deep, masks, lut, lut_id: None, bind_group, lens_u: [LensU::zeroed(); 2], rig_id: 0, shown_id: 0 }
        });
        let (overlay, overlay_layout) = overlay_pipeline(device, format, false);
        let (overlay_screen, _) = overlay_pipeline(device, format, true);
        let transition = Transition::new(device, format);
        Pipeline { pipeline, layout, sampler, srgb: format.is_srgb(), format, layers, transition, mixing: 0, styled: [false; 2], overlay, overlay_screen, overlay_layout, overlay_slots: Vec::new(), overlays: 0, dither: None, scope_buffer: None, scope_read: Default::default(), scope_tap: false }
    }

    /// Gets `overlays` ready to draw over the view (`size` pixels at
    /// `origin` in a `target` pixel target), uploading each picture once.
    pub fn prepare_overlays(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, overlays: &[OverlayDraw], size: [f32; 2], origin: [f32; 2], target: [f32; 2]) {
        self.overlays = overlays.len();
        for (k, d) in overlays.iter().enumerate() {
            let pic = &d.picture;
            if self.overlay_slots.len() <= k {
                let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("overlay"),
                    size: std::mem::size_of::<OverlayU>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let texture = plane(device, 1, 1, wgpu::TextureFormat::Rgba8Unorm);
                let order = plane(device, 1, 1, wgpu::TextureFormat::R8Unorm);
                let bind_group = bind_overlay(device, &self.overlay_layout, &uniforms, &self.sampler, &texture, &order);
                self.overlay_slots.push(OverlaySlot { uniforms, texture, order, styled: None, bind_group, picture: 0, screen: false });
            }
            // The style pass reads the picture as it is: display values, not
            // light, whatever the target.
            let style = d.style.map(|(spec, t)| {
                let mut u = self.mix_uniforms([pic.width as f32, pic.height as f32], [0.0, 0.0], &spec, t);
                u[0][3] = 0.0;
                u
            });
            let slot = &mut self.overlay_slots[k];
            let (pw, ph) = (pic.width as u32, pic.height as u32);
            let new = slot.picture != d.id;
            if new {
                slot.texture = plane(device, pw, ph, wgpu::TextureFormat::Rgba8Unorm);
                write(queue, &slot.texture.texture, &pic.rgba, pw, ph, 4);
                let (w, h) = if pic.order.is_some() { (pw, ph) } else { (1, 1) };
                slot.order = plane(device, w, h, wgpu::TextureFormat::R8Unorm);
                if let Some(order) = &pic.order {
                    write(queue, &slot.order.texture, order, w, h, 1);
                }
                slot.picture = d.id;
            }
            if new || slot.styled.is_some() != style.is_some() {
                slot.styled = style.map(|_| {
                    let uniforms = device.create_buffer(&wgpu::BufferDescriptor { label: Some("overlay style"), size: 64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                    let bind = bind_transition(device, &self.transition.layout, &uniforms, &self.sampler, &slot.texture, &slot.texture);
                    StyledSlot { plane: render_target(device, pw, ph, self.format), uniforms, bind }
                });
                let shown = slot.styled.as_ref().map_or(&slot.texture, |s| &s.plane);
                slot.bind_group = bind_overlay(device, &self.overlay_layout, &slot.uniforms, &self.sampler, shown, &slot.order);
            }
            if let (Some(s), Some(u)) = (&slot.styled, style) {
                queue.write_buffer(&s.uniforms, 0, bytemuck::cast_slice(&u));
            }
            let q = d.spot.quad(pic, (size[0].round() as usize, size[1].round() as usize));
            let f = |v: f64| v as f32;
            let (s, c) = q.turn.sin_cos();
            // Its opacity, fade, blur and reveal are applied on their own.
            let shade = d.grade.shade();
            let reach = crate::overlay::blur_reach(d.grade.blur, (pic.width, pic.height));
            let u = OverlayU {
                frame: [size[0], size[1], origin[0], origin[1]],
                target: [target[0], target[1], self.srgb as u8 as f32, f(d.black)],
                quad: [f(q.centre[0]), f(q.centre[1]), f(q.half[0]), f(q.half[1])],
                turn: [f(c), f(s), f(d.grade.opacity), if shade.is_neutral() { 0.0 } else { 1.0 }],
                grade: shade.uniforms(),
                show: [f(reach[0]), f(reach[1]), f(d.grade.reveal), pic.order.is_some() as u8 as f32],
                mode: [d.blend as u8 as f32, 0.0, 0.0, 0.0],
            };
            slot.screen = d.blend == crate::layers::Blend::Screen;
            queue.write_buffer(&slot.uniforms, 0, bytemuck::bytes_of(&u));
        }
    }

    /// Gets ready to draw `shown` through `camera` into a `size` pixel
    /// rectangle at `origin` in its target. The rig and pictures are
    /// uploaded only when they change.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, rig: &Rig, shown: &Shown, camera: &Camera, rig_from_view: &[M3], size: [f32; 2], origin: [f32; 2]) {
        self.mixing = 0;
        self.styled = [false; 2];
        self.overlays = 0;
        self.prepare_layer(0, device, queue, rig, shown, camera, rig_from_view, size, origin);
    }

    /// Gets a join ready after `prepare_frame` (prepared at the corner,
    /// `[0, 0]`): the incoming cut as the second layer, both drawn into
    /// pictures of the view's `size`, mixed by `spec` `p` of
    /// the way through into the view at `origin`.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_incoming(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, rig: &Rig, shown: &Shown, camera: &Camera, rig_from_view: &[M3], size: [f32; 2], origin: [f32; 2], spec: &crate::transition::Spec, p: f32) {
        self.prepare_layer(1, device, queue, rig, shown, camera, rig_from_view, size, [0.0, 0.0]);
        self.prepare_mix(device, queue, size, origin, spec, p, 2);
    }

    /// Gets an edge look ready after `prepare_frame` (at the corner): the
    /// cut drawn into a picture, `spec` `p` of the way over it, into the
    /// view at `origin`.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_edge(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: [f32; 2], origin: [f32; 2], spec: &crate::transition::Spec, p: f32) {
        self.prepare_mix(device, queue, size, origin, spec, p, 1);
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_mix(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: [f32; 2], origin: [f32; 2], spec: &crate::transition::Spec, p: f32, layers: usize) {
        let (w, h) = (size[0].round().max(1.0) as u32, size[1].round().max(1.0) as u32);
        self.transition.ready(device, &self.sampler, self.format, w, h);
        queue.write_buffer(&self.transition.uniforms, 0, bytemuck::cast_slice(&self.mix_uniforms(size, origin, spec, p)));
        self.mixing = layers;
    }

    /// A style alone, after `prepare_frame` (at the corner): the cut drawn
    /// into its picture, its style over it (`prepare_style`), into the
    /// view at `origin` as it is.
    pub fn prepare_styled(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: [f32; 2], origin: [f32; 2]) {
        self.prepare_mix(device, queue, size, origin, &crate::transition::Spec::default(), 0.0, 1);
    }

    /// Layer `layer`'s style `spec` at clip time `t`, after the pass that
    /// mixes it is ready (`prepare_incoming`, `prepare_edge`,
    /// `prepare_styled`).
    pub fn prepare_style(&mut self, queue: &wgpu::Queue, layer: usize, spec: &crate::transition::Spec, t: f32) {
        let Some(size) = self.transition.pictures.as_ref().map(|p| [p.size.0 as f32, p.size.1 as f32]) else { return };
        queue.write_buffer(&self.transition.style_uniforms[layer], 0, bytemuck::cast_slice(&self.mix_uniforms(size, [0.0, 0.0], spec, t)));
        self.styled[layer] = true;
    }

    /// The transition pass's values: `spec` `p` of the way (or at time `p`)
    /// over a `size` view at `origin`.
    fn mix_uniforms(&self, size: [f32; 2], origin: [f32; 2], spec: &crate::transition::Spec, p: f32) -> [[f32; 4]; 4] {
        let v = spec.values;
        [[spec.code() as f32, p, size[0] / size[1].max(1.0), if self.srgb { 1.0 } else { 0.0 }], [size[0], size[1], origin[0], origin[1]], [v[0], v[1], v[2], v[3]], [v[4], v[5], v[6], v[7]]]
    }

    /// Gets layer `layer` ready (see `prepare_frame`).
    #[allow(clippy::too_many_arguments)]
    fn prepare_layer(&mut self, layer: usize, device: &wgpu::Device, queue: &wgpu::Queue, rig: &Rig, shown: &Shown, camera: &Camera, rig_from_view: &[M3], size: [f32; 2], origin: [f32; 2]) {
        let (srgb, dither) = (self.srgb, self.dither);
        let (layout, sampler) = (&self.layout, &self.sampler);
        let l = &mut self.layers[layer];
        if l.rig_id != rig.id {
            l.set_rig(device, queue, rig, layout, sampler);
        }
        if l.shown_id != shown.id {
            l.upload(device, queue, &shown.frame, rig, layout, sampler);
            l.shown_id = shown.id;
        }
        let mut u = Uniforms::zeroed();
        u.dither = dither.map_or([0.0; 4], |n| [1.0, (n % 65536) as f32, 0.0, 0.0]);
        u.user = rows(camera.user);
        // A negative mapping means equirect; see the shader's `screen_ray`.
        u.screen = [size[0], size[1], camera.zoom as f32, camera.planet.map_or(-1.0, |d| d as f32)];
        let steps = rig_from_view.len().min(RS_STEPS_MAX);
        u.misc = [steps as f32, srgb as u8 as f32, origin[0], origin[1]];
        u.lenses = l.lens_u;
        u.grade = camera.grade.uniforms();
        if let Some(id) = camera.lut {
            let lut = crate::lut::get(id);
            if l.lut_id != Some(id) {
                l.lut = upload_lut(device, queue, &lut);
                l.lut_id = Some(id);
                l.bind_group = bind(device, layout, &l.uniforms, sampler, &l.slots, &l.deep, &l.masks, &l.lut);
            }
            let (lo, hi) = lut.domain;
            u.lut = [[1.0, camera.grade.lut.clamp(0.0, 1.0) as f32, lut.size as f32, 0.0], [lo[0], lo[1], lo[2], 0.0], [hi[0], hi[1], hi[2], 0.0]];
        }
        if rig.flat
            && let Some(p) = shown.frame.pictures.first()
        {
            u.flat = [1.0, p.width as f32 / p.height as f32, p.deep as u8 as f32, rig.hdr.code()];
            let c = &camera.crop;
            u.crop = [c.centre[0], c.centre[1], c.half, c.roll];
        }
        for (k, m) in rig_from_view.iter().take(steps).enumerate() {
            u.views[k * 3..k * 3 + 3].copy_from_slice(&rows(*m));
        }
        // Set whatever corrections are on: the blend needs it too (without
        // it the picture was black), and without exposure matching the
        // gains stay 1.
        if let Some(ring) = &rig.ring {
            u.seam = rows(ring.basis);
            u.seam[0][3] = FADE_FROM as f32;
            u.seam[1][3] = FADE_TO as f32;
        }
        for (lens, bins) in shown.fix.gains.0.iter().enumerate() {
            for (b, g) in bins.iter().enumerate() {
                u.gains[lens * BINS + b] = [g[0], g[1], g[2], 0.0];
            }
        }
        for (v, cells) in u.field.iter_mut().zip(shown.fix.field.shift.as_chunks::<4>().0) {
            v.copy_from_slice(cells);
        }
        for (v, bins) in u.cut.iter_mut().zip(shown.fix.field.cut.as_chunks::<4>().0) {
            v.copy_from_slice(bins);
        }
        queue.write_buffer(&l.uniforms, 0, bytemuck::bytes_of(&u));
    }

    /// The scopes' turn (gap 69), before the frame is prepared: a picture
    /// copied last frame is mapped, a mapped one measured into `feed`;
    /// whether to take a picture this frame (idle, and `SCOPE_EVERY` since
    /// the last).
    pub(super) fn scope_due(&mut self, device: &wgpu::Device, feed: &Scope) -> bool {
        let Some(bgra) = scope_order(self.format) else {
            feed.lock().expect("the scopes' feed").unreadable = true;
            return false;
        };
        let read = std::mem::take(&mut *self.scope_read.lock().expect("the scope's state"));
        let Some(b) = &self.scope_buffer else { return self.ask(feed) };
        let next = match read {
            ScopeRead::Copied => {
                let state = Arc::new(std::sync::atomic::AtomicU8::new(MAP_WAITING));
                let flag = state.clone();
                b.buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| flag.store(if r.is_ok() { MAP_DONE } else { MAP_FAILED }, Ordering::Release));
                ScopeRead::Mapping(state)
            }
            ScopeRead::Mapping(state) => {
                let _ = device.poll(wgpu::PollType::Poll);
                match state.load(Ordering::Acquire) {
                    MAP_WAITING => ScopeRead::Mapping(state),
                    MAP_FAILED => ScopeRead::Idle,
                    _ => {
                        let measured = crate::scopes::measure(&b.buffer.slice(..).get_mapped_range(), (b.size.0 as usize, b.size.1 as usize), b.row as usize, bgra, 2);
                        b.buffer.unmap();
                        let mut f = feed.lock().expect("the scopes' feed");
                        (f.latest, f.waveform) = (Some(Arc::new(measured)), None);
                        ScopeRead::Idle
                    }
                }
            }
            ScopeRead::Idle => return self.ask(feed),
        };
        *self.scope_read.lock().expect("the scope's state") = next;
        false
    }

    /// Whether the scopes want a picture now; if so, asked.
    fn ask(&self, feed: &Scope) -> bool {
        feed.lock().expect("the scopes' feed").ask(std::time::Instant::now())
    }

    /// A buffer to read a `size` picture back into.
    pub(super) fn scope_ready(&mut self, device: &wgpu::Device, size: [f32; 2]) {
        let (w, h) = (size[0].round().max(1.0) as u32, size[1].round().max(1.0) as u32);
        if self.scope_buffer.as_ref().is_some_and(|b| b.size == (w, h)) {
            return;
        }
        let row = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("scopes"), size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        self.scope_buffer = Some(ScopeBuffer { buffer, size: (w, h), row });
    }

    /// The cut's picture (styled, if it is) copied for the scopes.
    pub(super) fn scope_copy(&self, encoder: &mut wgpu::CommandEncoder) {
        let (Some(b), Some(pics)) = (&self.scope_buffer, &self.transition.pictures) else { return };
        if pics.size != b.size {
            return;
        }
        let from = if self.styled[0] { &pics.styled[0] } else { &pics.from };
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &from.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &b.buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(b.row), rows_per_image: Some(b.size.1) } },
            wgpu::Extent3d { width: b.size.0, height: b.size.1, depth_or_array_layers: 1 },
        );
        *self.scope_read.lock().expect("the scope's state") = ScopeRead::Copied;
    }

    /// Draws the prepared frame into `target`, within `clip`.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, clip: &Rectangle<u32>) {
        // A join, an edge look or a style: each cut into its picture first,
        // then its style over it into another.
        if let Some(pics) = &self.transition.pictures {
            for (layer, pic) in self.layers.iter().zip([&pics.from, &pics.to]).take(self.mixing) {
                pass_into(encoder, pic, &self.pipeline, &layer.bind_group);
            }
            for i in (0..self.mixing).filter(|&i| self.styled[i]) {
                pass_into(encoder, &pics.styled[i], &self.transition.pipeline, &pics.styles[i]);
            }
        }
        // Each styled overlay's picture under its style.
        for s in self.overlay_slots[..self.overlays].iter().filter_map(|slot| slot.styled.as_ref()) {
            pass_into(encoder, &s.plane, &self.transition.pipeline, &s.bind);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("stitch"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_scissor_rect(clip.x, clip.y, clip.width, clip.height);
        match &self.transition.pictures {
            Some(pics) if self.mixing > 0 => {
                pass.set_pipeline(&self.transition.pipeline);
                let styled = self.styled[0] as usize + 2 * (self.styled[1] && self.mixing > 1) as usize;
                pass.set_bind_group(0, &pics.mixes[styled], &[]);
            }
            _ => {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.layers[0].bind_group, &[]);
            }
        }
        pass.draw(0..3, 0..1);
        if self.overlays > 0 {
            for slot in &self.overlay_slots[..self.overlays] {
                pass.set_pipeline(if slot.screen { &self.overlay_screen } else { &self.overlay });
                pass.set_bind_group(0, &slot.bind_group, &[]);
                pass.draw(0..4, 0..1);
            }
        }
    }
}

/// One pass of `pipeline` over the whole of picture `pic`, cleared first.
fn pass_into(encoder: &mut wgpu::CommandEncoder, pic: &Plane, pipeline: &wgpu::RenderPipeline, bind: &wgpu::BindGroup) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("transition picture"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &pic.view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind, &[]);
    pass.draw(0..3, 0..1);
}

impl Layer {
    fn set_rig(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, rig: &Rig, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler) {
        if rig.flat {
            self.masks = [0, 1].map(|_| plane(device, 1, 1, wgpu::TextureFormat::R8Unorm));
            self.lens_u = [LensU::zeroed(); 2];
            self.bind_group = bind(device, layout, &self.uniforms, sampler, &self.slots, &self.deep, &self.masks, &self.lut);
            self.rig_id = rig.id;
            self.shown_id = 0;
            return;
        }
        self.masks = [0, 1].map(|i| {
            let l = &rig.lenses[i];
            let [w, h] = l.calib_dim;
            let p = plane(device, w as u32, h as u32, wgpu::TextureFormat::R8Unorm);
            write(queue, &p.texture, &l.edge, w as u32, h as u32, 1);
            p
        });
        self.lens_u = [0, 1].map(|i| lens_uniform(&rig.lenses[i]));
        self.bind_group = bind(device, layout, &self.uniforms, sampler, &self.slots, &self.deep, &self.masks, &self.lut);
        self.rig_id = rig.id;
        self.shown_id = 0;
    }

    /// Uploads a frame's pictures and points each lens at its part of them.
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &Frame, rig: &Rig, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler) {
        let mut rebind = false;
        for (slot, pic) in frame.pictures.iter().enumerate().take(2) {
            let bytes = if pic.deep { 2 } else { 1 };
            let (y, uv) = if pic.deep { &mut self.deep[slot] } else { &mut self.slots[slot] };
            if y.texture.width() != pic.width || y.texture.height() != pic.height {
                (*y, *uv) = if pic.deep {
                    deep_planes(device, pic.width, pic.height)
                } else {
                    (plane(device, pic.width, pic.height, wgpu::TextureFormat::R8Unorm), plane(device, pic.width / 2, pic.height / 2, wgpu::TextureFormat::Rg8Unorm))
                };
                rebind = true;
            }
            write(queue, &y.texture, pic.y(), pic.width, pic.height, bytes);
            write(queue, &uv.texture, pic.uv(), pic.width / 2, pic.height / 2, 2 * bytes);
        }
        if rebind {
            self.bind_group = bind(device, layout, &self.uniforms, sampler, &self.slots, &self.deep, &self.masks, &self.lut);
        }
        for (i, lens) in rig.lenses.iter().enumerate().take(2) {
            let track = rig.tracks[lens.input];
            let (slot, pic) = match frame.layout {
                Layout::SideBySide => (0, &frame.pictures[0]),
                Layout::PerTrack => (track as usize, &frame.pictures[track as usize]),
            };
            let cell = if frame.layout == Layout::SideBySide { pic.height } else { pic.width } as f64;
            let s = cell / (lens.calib_dim[0] as f64 * lens.calib_to_picture.a[0][0]); // picture width, see stitch.rs
            let off_x = if frame.layout == Layout::SideBySide { track as f64 * cell } else { 0.0 };
            let (w, h) = (pic.width as f64, pic.height as f64);
            let a = &lens.calib_to_picture;
            let u = &mut self.lens_u[i];
            u.a0 = [(s * a.a[0][0] / w) as f32, (s * a.a[0][1] / w) as f32, ((s * a.t[0] + off_x) / w) as f32, lens.mirror as u8 as f32];
            // The slot, plus 2 for its 10-bit planes.
            u.a1 = [(s * a.a[1][0] / h) as f32, (s * a.a[1][1] / h) as f32, (s * a.t[1] / h) as f32, (slot + 2 * pic.deep as usize) as f32];
        }
    }
}

impl shader::Primitive for Primitive {
    type Pipeline = Pipeline;

    fn prepare(&self, p: &mut Pipeline, device: &wgpu::Device, queue: &wgpu::Queue, bounds: &Rectangle, viewport: &Viewport) {
        let px = *bounds * viewport.scale_factor();
        let (size, origin) = ([px.width, px.height], [px.x, px.y]);
        // Through a join both cuts are drawn into pictures of their own, at
        // their corner; the transition's pass puts them in the view.
        // The scopes read the cut's picture: drawn into one, as a style's.
        let tap = self.scope.as_ref().is_some_and(|feed| p.scope_due(device, feed));
        p.scope_tap = tap;
        if tap {
            p.scope_ready(device, size);
        }
        let corner = if self.incoming.is_some() || self.edge.is_some() || self.style.is_some() || tap { [0.0, 0.0] } else { origin };
        p.prepare_frame(device, queue, &self.rig, &self.shown, &self.camera, &self.rig_from_view, size, corner);
        if let Some(i) = &self.incoming {
            p.prepare_incoming(device, queue, &i.rig, &i.shown, &i.camera, &i.rig_from_view, size, origin, &i.transition, i.mix);
            if let Some((spec, t)) = &i.style {
                p.prepare_style(queue, 1, spec, *t);
            }
        } else if let Some((spec, q)) = &self.edge {
            p.prepare_edge(device, queue, size, origin, spec, *q);
        } else if self.style.is_some() || tap {
            p.prepare_styled(device, queue, size, origin);
        }
        if let Some((spec, t)) = &self.style {
            p.prepare_style(queue, 0, spec, *t);
        }
        let target = viewport.physical_size();
        p.prepare_overlays(device, queue, &self.overlays, size, origin, [target.width as f32, target.height as f32]);
    }

    fn render(&self, p: &Pipeline, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, clip: &Rectangle<u32>) {
        p.draw(encoder, target, clip);
        if p.scope_tap {
            p.scope_copy(encoder);
        }
    }
}

fn lens_uniform(l: &Lens) -> LensU {
    let f = |v: f64| v as f32;
    LensU {
        r: rows(l.cam_from_rig),
        k: [f(l.k[0]), f(l.k[1]), f(l.k[2]), f(l.k[3])],
        k5p: [f(l.k[4]), f(l.p[0]), f(l.p[1]), f(l.skew)],
        fc: [f(l.focal[0]), f(l.focal[1]), f(l.centre[0]), f(l.centre[1])],
        a0: [0.0; 4],
        a1: [0.0; 4],
        lim: [f(l.fov_limit), f(l.blend.limit), f(l.blend.width), 0.0],
        calib: [l.calib_dim[0] as f32, l.calib_dim[1] as f32, 0.0, 0.0],
    }
}

fn rows(m: M3) -> [[f32; 4]; 3] {
    m.map(|r| [r[0] as f32, r[1] as f32, r[2] as f32, 0.0])
}

fn plane(device: &wgpu::Device, w: u32, h: u32, format: wgpu::TextureFormat) -> Plane {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    Plane { texture, view }
}

/// A 10-bit picture's Y and UV planes, `w` × `h`.
fn deep_planes(device: &wgpu::Device, w: u32, h: u32) -> (Plane, Plane) {
    (plane(device, w, h, wgpu::TextureFormat::R16Uint), plane(device, (w / 2).max(1), (h / 2).max(1), wgpu::TextureFormat::Rg16Uint))
}

fn write(queue: &wgpu::Queue, texture: &wgpu::Texture, data: &[u8], w: u32, h: u32, bpp: u32) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: Some(h) },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}

/// The overlays' pipeline: `overlay.wgsl` over a triangle strip, blended
/// premultiplied over what's drawn.
/// The transition's pass: its pipeline, its uniforms (`transition.wgsl`'s
/// `T`), and the two pictures it reads, made for the view's size.
struct Transition {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    /// The mixing pass's values, and each layer's style pass's.
    uniforms: wgpu::Buffer,
    style_uniforms: [wgpu::Buffer; 2],
    pictures: Option<Pictures>,
}

/// Each layer drawn into a picture, and again with its style over it
/// (`styled`); the mixing pass reads either (`mixes`, by which layers
/// are styled: 1 the first, 2 the second), a style pass its raw one.
struct Pictures {
    size: (u32, u32),
    from: Plane,
    to: Plane,
    styled: [Plane; 2],
    mixes: [wgpu::BindGroup; 4],
    styles: [wgpu::BindGroup; 2],
}

impl Transition {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Transition {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("transition"), source: wgpu::ShaderSource::Wgsl(concat!(include_str!("transition.wgsl"), include_str!("style.wgsl")).into()) });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("transition"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                texture(2),
                texture(3),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&layout], push_constant_ranges: &[] });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("transition"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("tvs"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("tfs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
            multiview: None,
            cache: None,
        });
        let buffer = || device.create_buffer(&wgpu::BufferDescriptor { label: Some("transition"), size: 64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Transition { pipeline, layout, uniforms: buffer(), style_uniforms: [buffer(), buffer()], pictures: None }
    }

    /// The two pictures at `w` × `h`, made again only when the size changes.
    fn ready(&mut self, device: &wgpu::Device, sampler: &wgpu::Sampler, format: wgpu::TextureFormat, w: u32, h: u32) {
        if self.pictures.as_ref().is_some_and(|p| p.size == (w, h)) {
            return;
        }
        let picture = || render_target(device, w, h, format);
        let (from, to, styled) = (picture(), picture(), [picture(), picture()]);
        let bind = |uniforms: &wgpu::Buffer, a: &Plane, b: &Plane| bind_transition(device, &self.layout, uniforms, sampler, a, b);
        let mixes = [0, 1, 2, 3].map(|k| bind(&self.uniforms, if k & 1 == 1 { &styled[0] } else { &from }, if k & 2 == 2 { &styled[1] } else { &to }));
        let styles = [bind(&self.style_uniforms[0], &from, &to), bind(&self.style_uniforms[1], &to, &from)];
        self.pictures = Some(Pictures { size: (w, h), from, to, styled, mixes, styles });
    }
}

/// A picture `w` × `h` to draw into and read from.
fn render_target(device: &wgpu::Device, w: u32, h: u32, format: wgpu::TextureFormat) -> Plane {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("transition picture"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        // Copied out too: the scopes read the cut's picture (gap 69).
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    Plane { texture, view }
}

/// The transition pass reading `a` and `b` with `uniforms`.
fn bind_transition(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, uniforms: &wgpu::Buffer, sampler: &wgpu::Sampler, a: &Plane, b: &Plane) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("transition"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&a.view) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&b.view) },
        ],
    })
}

/// The stitch pass's bindings: its uniforms, the sampler, the lens and
/// picture planes (8-bit, then the deep ones), the masks and the LUT.
fn stitch_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: binding < 6 },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let deep_entry = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    };
device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            tex_entry(2),
            tex_entry(3),
            tex_entry(4),
            tex_entry(5),
            tex_entry(6),
            tex_entry(7),
            deep_entry(8),
            deep_entry(9),
            deep_entry(10),
            deep_entry(11),
            wgpu::BindGroupLayoutEntry {
                binding: 12,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D3, multisampled: false },
                count: None,
            },
        ],
    })
}

/// `screen`: blended as `layers::Blend::Screen` (what's drawn plus the
/// picture, less their product), else premultiplied over.
fn overlay_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat, screen: bool) -> (wgpu::RenderPipeline, wgpu::BindGroupLayout) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("overlay"),
        source: wgpu::ShaderSource::Wgsl(concat!(include_str!("overlay.wgsl"), include_str!("grade.wgsl")).into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("overlay"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                count: None,
            },
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&layout], push_constant_ranges: &[] });
    let over = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
    let colour = if screen { wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrc, operation: wgpu::BlendOperation::Add } } else { over };
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("overlay"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState { module: &shader, entry_point: Some("ovs"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("ofs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState { color: colour, alpha: over }), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview: None,
        cache: None,
    });
    (pipeline, layout)
}

fn bind_overlay(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, uniforms: &wgpu::Buffer, sampler: &wgpu::Sampler, texture: &Plane, order: &Plane) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("overlay"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&texture.view) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&order.view) },
        ],
    })
}

#[allow(clippy::too_many_arguments)]
fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniforms: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    slots: &[(Plane, Plane); 2],
    deep: &[(Plane, Plane); 2],
    masks: &[Plane; 2],
    lut: &Plane,
) -> wgpu::BindGroup {
    fn tex(binding: u32, p: &Plane) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(&p.view) }
    }
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            tex(2, &slots[0].0),
            tex(3, &slots[0].1),
            tex(4, &slots[1].0),
            tex(5, &slots[1].1),
            tex(6, &masks[0]),
            tex(7, &masks[1]),
            tex(8, &deep[0].0),
            tex(9, &deep[0].1),
            tex(10, &deep[1].0),
            tex(11, &deep[1].1),
            tex(12, lut),
        ],
    })
}

/// An `n`³ RGBA half-float 3D texture for a LUT: filterable without any
/// device feature, so the hardware interpolates it trilinearly, as
/// `Lut::apply` does; f16's 11 bits are finer than a 10-bit step.
fn lut_texture(device: &wgpu::Device, n: u32) -> Plane {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lut"),
        size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: n },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    Plane { texture, view }
}

/// `lut` uploaded: the .cube order (red fastest) is the texture's x, y, z.
fn upload_lut(device: &wgpu::Device, queue: &wgpu::Queue, lut: &crate::lut::Lut) -> Plane {
    let n = lut.size as u32;
    let plane = lut_texture(device, n);
    let data: Vec<u8> = lut.table.iter().flat_map(|c| [c[0], c[1], c[2], 1.0]).flat_map(|v| to_half(v).to_le_bytes()).collect();
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture: &plane.texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        &data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * 8), rows_per_image: Some(n) },
        wgpu::Extent3d { width: n, height: n, depth_or_array_layers: n },
    );
    plane
}

/// An IEEE half-precision float's bits, rounded to nearest.
fn to_half(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let man = bits & 0x7f_ffff;
    if v.is_nan() {
        return 0x7e00;
    }
    if exp >= 31 {
        return sign | 0x7c00;
    }
    if exp <= 0 {
        if exp < -10 {
            return sign;
        }
        let m = (man | 0x80_0000) >> (1 - exp);
        return sign | ((m + 0x1000) >> 13) as u16;
    }
    sign | ((((exp as u32) << 10) | (man >> 13)) + ((man >> 12) & 1)) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scopes_read_8_bit_pictures_only() {
        use wgpu::TextureFormat as F;
        assert_eq!((scope_order(F::Bgra8UnormSrgb), scope_order(F::Rgba8Unorm), scope_order(F::Rgba16Float)), (Some(true), Some(false), None));
    }

    #[test]
    fn the_scopes_ask_every_so_often_and_forget_when_closed() {
        let t0 = std::time::Instant::now();
        let mut f = ScopeFeed::default();
        assert!(f.ask(t0), "the first at once");
        assert!(!f.ask(t0 + SCOPE_EVERY / 2) && f.ask(t0 + SCOPE_EVERY));
        f.latest = Some(Arc::new(crate::scopes::measure(&[0; 4], (1, 1), 4, false, 1)));
        assert!(f.ask(t0 + SCOPE_EVERY * 2) && f.latest.is_some(), "kept while open");
        assert!(f.ask(t0 + SCOPE_EVERY * 2 + SCOPE_STALE) && f.latest.is_none(), "reopened: the old picture's measure gone");
    }
}
