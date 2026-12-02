//! Screenshots of a seat's own view: its workspace as it sees it (scrolled
//! its way, its pointer, focus borders, its screen's layer surfaces),
//! whether or not a screen shows it. `wm msg seat N screenshot FILE` asks;
//! the backend draws it with its next frame (`State::take_shots`), off
//! screen, and the reply waits for it.

use std::{
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    time::Instant,
};

use serde_json::{Value, json};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, ExportMem, Offscreen,
            damage::OutputDamageTracker,
            element::{
                AsRenderElements,
                memory::MemoryRenderBufferRenderElement,
                surface::WaylandSurfaceRenderElement,
                utils::{CropRenderElement, RescaleRenderElement},
            },
            gles::{GlesRenderer, GlesTexture},
        },
    },
    desktop::{Window, layer_map_for_output},
    reexports::wayland_server::protocol::{wl_buffer::WlBuffer, wl_shm},
    utils::{Physical, Point, Rectangle, Scale, Size, Transform},
    wayland::{shell::wlr_layer::Layer, shm},
};

use crate::{
    backend::BACKGROUND,
    ipc::reply,
    layout::DURATION,
    protocols::{
        activation::MappedAt,
        decorations::{WindowElement, window_surfaces},
    },
    state::{NOBODY, ScreenId, State, WorkspaceId},
};

smithay::backend::renderer::element::render_elements! {
    pub ShotElement<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Cursor=MemoryRenderBufferRenderElement<GlesRenderer>,
    Window=CropRenderElement<RescaleRenderElement<WindowElement>>,
}

/// A screenshot asked for, and who waits for it.
pub struct Shot {
    pub seat: usize,
    pub path: PathBuf,
    pub stream: UnixStream,
}

impl State {
    /// Take the screenshots asked for since the last frame, and reply.
    pub fn take_shots(&mut self, renderer: &mut GlesRenderer) {
        // Each frame: menus that closed let go of their seats.
        self.end_menus();
        for shot in std::mem::take(&mut self.shots) {
            let result = if self.is_locked() {
                Err("the session is locked".into())
            } else {
                self.shoot(renderer, shot.seat, &shot.path)
            };
            let _ = reply(&shot.stream, result);
        }
        self.take_captures(renderer);
        self.take_screencopies(renderer);
        self.lock_frame_done();
    }

    /// Answer the screenshots asked for with `error` (no renderer now).
    pub fn fail_shots(&mut self, error: &str) {
        for shot in std::mem::take(&mut self.shots) {
            let _ = reply(&shot.stream, Err(error.into()));
        }
        self.fail_captures();
        self.fail_screencopies();
    }

    /// `seat`'s view, written to `path` as a PNG; its size in the reply.
    fn shoot(&mut self, renderer: &mut GlesRenderer, seat: usize, path: &Path) -> Result<Value, String> {
        let now = Instant::now();
        let ws = self.seats[seat].workspace;
        let screen = self.screen_of(ws);
        let size = screen.map_or_else(|| self.workspaces[&ws].size(), |id| self.screen_size(id));
        let size: Size<i32, Physical> = (size.w.max(1), size.h.max(1)).into();
        let elements = self.view_elements(renderer, ws, seat, screen, None, true, now);
        let pixels = render_rgba(renderer, size, &elements)?;
        write_png(path, size.w as u32, size.h as u32, &pixels)?;
        Ok(json!({ "path": path, "width": size.w, "height": size.h }))
    }

    /// What screen `id` shows: its viewer's view, or (unplugged, `wm msg
    /// screen-remove`) nothing but the background.
    /// `capture`: for a screenshot or screen capture, so without the
    /// config's `uncaptured_layers`.
    pub fn screen_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        id: ScreenId,
        capture: bool,
        now: Instant,
    ) -> Vec<ShotElement> {
        let Some((ws, viewer)) = self.shown_on(id) else { return Vec::new() };
        if self.is_locked() {
            return self.lock_elements(renderer, id);
        }
        let viewer = viewer.unwrap_or(NOBODY);
        let slide = self.slide(id, ws, viewer, now);
        self.view_elements(renderer, ws, viewer, Some(id), slide, capture, now)
    }

    /// Workspace `ws` as seat `viewer` sees it, with `screen`'s layer
    /// surfaces, front to back: pointers, layers above the windows, the
    /// windows, layers below. Mid-`slide` (the workspace it leaves, and how
    /// far down `ws` still is), both workspaces' windows, a screen apart.
    /// `capture` leaves out the config's `uncaptured_layers`.
    #[allow(clippy::too_many_arguments)]
    pub fn view_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        ws: WorkspaceId,
        viewer: usize,
        screen: Option<ScreenId>,
        slide: Option<(WorkspaceId, f64)>,
        capture: bool,
        now: Instant,
    ) -> Vec<ShotElement> {
        let mut elements = self.pointers_of(renderer, ws, viewer, now);
        // A full-screen window covering the screen hides the bar.
        let covered = self.workspaces[&ws].covered(viewer, now);
        let layers = |renderer: &mut GlesRenderer, upper: bool| -> Vec<ShotElement> {
            let Some(id) = screen else { return Vec::new() };
            let map = layer_map_for_output(&self.screens[&id].output);
            map.layers()
                .rev()
                .filter(|l| matches!(l.layer(), Layer::Overlay | Layer::Top) == upper)
                .filter(|l| !(covered && l.layer() == Layer::Top))
                .filter(|l| !capture || !self.config.uncaptured_layers.iter().any(|n| n == l.namespace()))
                .filter_map(|l| map.layer_geometry(l).map(|geo| (geo.loc, l)))
                .flat_map(|(loc, l)| {
                    l.render_elements::<WaylandSurfaceRenderElement<_>>(
                        renderer,
                        loc.to_physical(1),
                        Scale::from(1.0),
                        1.0,
                    )
                })
                .map(ShotElement::Surface)
                .collect()
        };
        elements.extend(layers(renderer, true));
        let below = layers(renderer, false);
        let dy = slide.map_or(0.0, |(_, dy)| dy);
        elements.extend(self.window_elements(renderer, ws, viewer, dy.round() as i32, covered, now));
        if let Some((from, dy)) = slide {
            let height = self.workspaces[&ws].size().h as f64;
            let dy = dy - height.copysign(dy);
            elements.extend(self.window_elements(renderer, from, viewer, dy.round() as i32, false, now));
        }
        elements.extend(below);
        elements
    }

    /// The windows of `ws` and their borders as `viewer` sees them, `dy`
    /// lower; one that just opened fades in and grows to its size.
    fn window_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        ws: WorkspaceId,
        viewer: usize,
        dy: i32,
        covered: bool,
        now: Instant,
    ) -> Vec<ShotElement> {
        let mut elements = Vec::new();
        let workspace = &self.workspaces[&ws];
        let placed: Vec<_> = self
            .placed(ws, viewer, now)
            .into_iter()
            // Covered, only the full-screen window and dialogs show: the
            // neighbors' borders reach into its edges, and would show
            // through a translucent one.
            .filter(|(w, _)| !covered || workspace.is_fullscreen(w) || workspace.is_floating(w))
            .map(|(w, r)| (w, Rectangle::new(r.loc + Point::from((0, dy)), r.size)))
            .collect();
        // Only for someone looking (`State::animates`).
        let animate = viewer < self.seats.list.len() && self.animates(viewer);
        // Windows are cut to the area: the strip of columns runs on past
        // it, and the next one's edge would show under a bar (or where a
        // hidden or uncaptured bar was). Full-screen ones fill the screen.
        let area = self.workspaces[&ws].area();
        let area = Rectangle::new(area.loc.to_physical(1), area.size.to_physical(1));
        let everywhere = Rectangle::new((-(1 << 20), -(1 << 20)).into(), (1 << 21, 1 << 21).into());
        for (window, slot) in placed.into_iter().rev() {
            let loc = slot.loc;
            let fullscreen = self.workspaces[&ws].is_fullscreen(&window);
            // Cut to its room: a window bigger than its column would reach
            // into the gap and onto the next column.
            let size = window.geometry().size;
            let geo = Rectangle::new(loc, (size.w.min(slot.size.w), size.h.min(slot.size.h)).into());
            let opened = if animate { opening(&window, now) } else { 1.0 };
            let alpha = opened as f32;
            let origin = (geo.loc + Point::from((geo.size.w / 2, geo.size.h / 2))).to_physical(1);
            let room = if fullscreen { everywhere } else { area };
            let grow = |e| {
                let grown = RescaleRenderElement::from_element(e, origin, OPEN_SCALE + (1.0 - OPEN_SCALE) * opened);
                CropRenderElement::from_element(grown, 1.0, room).map(ShotElement::Window)
            };
            // Its menus, its border, then it: a window over it (a
            // full-screen one, a dialog) covers all of them.
            let (popups, own) = window_surfaces(renderer, &window, geo, alpha, fullscreen);
            elements.extend(popups.into_iter().filter_map(grow));
            // Only for a window in the area: a neighbor's border would lie
            // in the gap at its edge.
            if !fullscreen && geo.overlaps(self.workspaces[&ws].area()) {
                elements
                    .extend(self.border_of(renderer, &window, geo, alpha).and_then(|b| grow(WindowElement::Border(b))));
            }
            elements.extend(own.into_iter().filter_map(grow));
        }
        elements
    }
}

/// How small a window starts as it opens.
const OPEN_SCALE: f64 = 0.9;

/// How far `window` is through opening: 0 just mapped, 1 open (eased out).
fn opening(window: &Window, now: Instant) -> f64 {
    let Some(mapped) = window.user_data().get::<MappedAt>() else { return 1.0 };
    let t = (now.saturating_duration_since(mapped.0).as_secs_f64() / DURATION.as_secs_f64()).min(1.0);
    1.0 - (1.0 - t).powi(3)
}

/// `elements` drawn off screen at `size`: RGBA rows, top first.
pub fn render_rgba(
    renderer: &mut GlesRenderer,
    size: Size<i32, Physical>,
    elements: &[ShotElement],
) -> Result<Vec<u8>, String> {
    fn error(what: &'static str) -> impl Fn(smithay::backend::renderer::gles::GlesError) -> String {
        move |err| format!("{what}: {err}")
    }
    let buffer_size = size.to_logical(1).to_buffer(1, Transform::Normal);
    let mut texture: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, buffer_size).map_err(error("texture"))?;
    let mut target = renderer.bind(&mut texture).map_err(error("bind"))?;
    let mut damage = OutputDamageTracker::new(size, 1.0, Transform::Normal);
    damage.render_output(renderer, &mut target, 0, elements, BACKGROUND).map_err(|err| format!("render: {err:?}"))?;
    let mapping = renderer
        .copy_framebuffer(&target, Rectangle::from_size(buffer_size), Fourcc::Abgr8888)
        .map_err(error("copy"))?;
    Ok(renderer.map_texture(&mapping).map_err(error("map"))?.to_vec())
}

/// Why drawing into a client's shm buffer failed.
pub enum CopyError {
    /// The buffer isn't the frame's size or format, or can't be reached.
    Buffer(String),
    /// Drawing the frame failed.
    Render(String),
}

impl std::fmt::Display for CopyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (Self::Buffer(err) | Self::Render(err)) = self;
        f.write_str(err)
    }
}

/// Draw `elements` (a screen of `size`) and copy its `region` into the
/// client's shm `buffer`, which must be the region's size.
pub fn copy_to_shm(
    renderer: &mut GlesRenderer,
    buffer: &WlBuffer,
    size: Size<i32, Physical>,
    region: Rectangle<i32, Physical>,
    elements: &[ShotElement],
) -> Result<(), CopyError> {
    let fits = shm::with_buffer_contents(buffer, |_, _, data| {
        data.width == region.size.w
            && data.height == region.size.h
            && data.stride >= region.size.w * 4
            && matches!(data.format, wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888)
    });
    if !matches!(fits, Ok(true)) {
        return Err(CopyError::Buffer("the buffer isn't the frame's size or format".into()));
    }
    let rgba = render_rgba(renderer, size, elements).map_err(CopyError::Render)?;
    let full_row = size.w as usize * 4;
    let row = region.size.w as usize * 4;
    let x0 = region.loc.x as usize * 4;
    shm::with_buffer_contents_mut(buffer, |ptr, len, data| {
        let (offset, stride) = (data.offset as usize, data.stride as usize);
        if offset + stride * (region.size.h as usize - 1) + row > len {
            return Err(CopyError::Buffer("the buffer is too small".into()));
        }
        // SAFETY: the range was checked against the pool's length above.
        let pool = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
        for y in 0..region.size.h as usize {
            let src = &rgba[(region.loc.y as usize + y) * full_row + x0..][..row];
            let dst = &mut pool[offset + y * stride..][..row];
            // RGBA bytes to the little-endian ARGB words shm wants: BGRA.
            for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
                *d = [s[2], s[1], s[0], s[3]];
            }
        }
        Ok(())
    })
    .map_err(|err| CopyError::Buffer(format!("buffer access: {err:?}")))?
}

/// RGBA rows, top first.
fn write_png(path: &Path, width: u32, height: u32, pixels: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|err| err.to_string())?;
    writer.write_image_data(pixels).map_err(|err| err.to_string())
}
