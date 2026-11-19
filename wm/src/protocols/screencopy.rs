//! `wlr-screencopy` (`zwlr_screencopy_manager_v1`, version 3, shm buffers):
//! screen capture for the recorders that don't speak `ext-image-copy-capture`
//! yet (wf-recorder). A frame is a screen, or a part of it
//! (`capture_output_region`, in the screen's coordinates), showing what
//! capture.rs's screen captures show: the viewer's view without the config's
//! `uncaptured_layers`, with the pointers if the client asks.
//!
//! A frame copied is drawn with the backend's next frame. `copy_with_damage`
//! waits for something in its part of the screen to change (the first one
//! of a client's screen and part goes out at once), and says what did.

use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use smithay::{
    backend::renderer::{
        damage::OutputDamageTracker,
        element::{Element, Kind},
        gles::GlesRenderer,
    },
    output::Output,
    reexports::{
        wayland_protocols_wlr::screencopy::v1::server::{
            zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
            zwlr_screencopy_manager_v1::{self, ZwlrScreencopyManagerV1},
        },
        wayland_server::{
            Client, DataInit, DisplayHandle, New, Resource,
            backend::ClientId,
            protocol::{wl_buffer::WlBuffer, wl_shm},
        },
    },
    utils::{Clock, Monotonic, Physical, Rectangle, Transform},
    wayland::{Dispatch2, GlobalDispatch2, shm},
};

use crate::{
    backend::shot::render_rgba,
    state::{ScreenId, State},
};

pub struct Screencopy {
    pending: Vec<Pending>,
    /// What each client last got of a screen's part, for `copy_with_damage`.
    damage: HashMap<(ClientId, u32, [i32; 4]), OutputDamageTracker>,
    clock: Clock<Monotonic>,
}

/// A frame copied, waiting for the next drawing.
struct Pending {
    frame: ZwlrScreencopyFrameV1,
    buffer: WlBuffer,
    with_damage: bool,
}

pub struct ManagerGlobal;
pub struct ManagerData;

/// A frame: which screen, which part of it (in its pixels), and whether
/// the pointers show.
pub struct FrameData {
    screen: ScreenId,
    region: Rectangle<i32, Physical>,
    cursor: bool,
    copied: AtomicBool,
}

impl Screencopy {
    pub fn new(dh: &DisplayHandle) -> Self {
        dh.create_global::<State, ZwlrScreencopyManagerV1, ManagerGlobal>(3, ManagerGlobal);
        Self { pending: Vec::new(), damage: HashMap::new(), clock: Clock::new() }
    }
}

impl GlobalDispatch2<ZwlrScreencopyManagerV1, State> for ManagerGlobal {
    fn bind(
        &self,
        _state: &mut State,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZwlrScreencopyManagerV1>,
        data_init: &mut DataInit<'_, State>,
    ) {
        data_init.init(resource, ManagerData);
    }
}

impl Dispatch2<ZwlrScreencopyManagerV1, State> for ManagerData {
    fn request(
        &self,
        state: &mut State,
        _client: &Client,
        _resource: &ZwlrScreencopyManagerV1,
        request: zwlr_screencopy_manager_v1::Request,
        _dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, State>,
    ) {
        let (frame, cursor, output, region) = match request {
            zwlr_screencopy_manager_v1::Request::CaptureOutput { frame, overlay_cursor, output } => {
                (frame, overlay_cursor != 0, output, None)
            }
            zwlr_screencopy_manager_v1::Request::CaptureOutputRegion { frame, overlay_cursor, output, x, y, width, height } => {
                (frame, overlay_cursor != 0, output, Some(Rectangle::<i32, Physical>::new((x, y).into(), (width, height).into())))
            }
            _ => return,
        };
        let screen = Output::from_resource(&output).and_then(|o| state.screens.values().find(|s| s.output == o).map(|s| s.id));
        let whole = screen.map(|id| {
            let size = state.screen_size(id);
            Rectangle::<i32, Physical>::from_size((size.w.max(1), size.h.max(1)).into())
        });
        // A part asked for is cut to the screen; nothing left, it fails.
        let region = match (whole, region) {
            (Some(whole), Some(part)) => part.intersection(whole),
            (whole, None) => whole,
            (None, Some(_)) => None,
        };
        let (Some(screen), Some(region)) = (screen, region.filter(|r| r.size.w > 0 && r.size.h > 0)) else {
            let frame = data_init.init(frame, FrameData {
                screen: ScreenId(u32::MAX),
                region: Rectangle::default(),
                cursor,
                copied: AtomicBool::new(true),
            });
            frame.failed();
            return;
        };
        let frame = data_init.init(frame, FrameData { screen, region, cursor, copied: AtomicBool::new(false) });
        let (w, h) = (region.size.w as u32, region.size.h as u32);
        frame.buffer(wl_shm::Format::Xrgb8888, w, h, w * 4);
        if frame.version() >= 3 {
            frame.buffer_done();
        }
    }
}

impl Dispatch2<ZwlrScreencopyFrameV1, State> for FrameData {
    fn request(
        &self,
        state: &mut State,
        _client: &Client,
        resource: &ZwlrScreencopyFrameV1,
        request: zwlr_screencopy_frame_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
        let (buffer, with_damage) = match request {
            zwlr_screencopy_frame_v1::Request::Copy { buffer } => (buffer, false),
            zwlr_screencopy_frame_v1::Request::CopyWithDamage { buffer } => (buffer, true),
            _ => return,
        };
        if self.copied.swap(true, Ordering::Relaxed) {
            resource.post_error(zwlr_screencopy_frame_v1::Error::AlreadyUsed, "frame already copied");
            return;
        }
        state.screencopy.pending.push(Pending { frame: resource.clone(), buffer, with_damage });
    }
}

impl State {
    /// Answer the frames copied that have something to show.
    pub fn take_screencopies(&mut self, renderer: &mut GlesRenderer) {
        if self.screencopy.pending.is_empty() {
            return;
        }
        let now = Instant::now();
        // Clients gone take their damage trackers with them.
        let alive: Vec<ClientId> = self.screencopy.pending.iter().filter_map(|p| p.frame.client().map(|c| c.id())).collect();
        if self.screencopy.damage.len() > 32 {
            self.screencopy.damage.retain(|(client, _, _), _| alive.contains(client));
        }
        for p in std::mem::take(&mut self.screencopy.pending) {
            if !p.frame.is_alive() {
                continue;
            }
            let data = p.frame.data::<FrameData>().unwrap();
            let (screen, region, cursor) = (data.screen, data.region, data.cursor);
            if !self.screens.contains_key(&screen) || self.is_locked() {
                p.frame.failed();
                continue;
            }
            let size = self.screen_size(screen);
            let size = (size.w.max(1), size.h.max(1)).into();
            let elements: Vec<_> = self
                .screen_elements(renderer, screen, true, now)
                .into_iter()
                .filter(|e| cursor || e.kind() != Kind::Cursor)
                .collect();
            let Some(client) = p.frame.client() else { continue };
            let key = (client.id(), screen.0, [region.loc.x, region.loc.y, region.size.w, region.size.h]);
            let fresh = !self.screencopy.damage.contains_key(&key);
            let tracker = self.screencopy.damage.entry(key).or_insert_with(|| OutputDamageTracker::new(size, 1.0, Transform::Normal));
            let changed: Vec<Rectangle<i32, Physical>> = match tracker.damage_output(1, &elements) {
                Ok((Some(damage), _)) => damage.iter().filter_map(|r| r.intersection(region)).collect(),
                _ => Vec::new(),
            };
            if p.with_damage && !fresh && changed.is_empty() {
                self.screencopy.pending.push(p);
                continue;
            }
            match copy_part(renderer, &p.buffer, size, region, &elements) {
                Ok(()) => {
                    p.frame.flags(zwlr_screencopy_frame_v1::Flags::empty());
                    if p.with_damage {
                        let rects = if fresh { vec![region] } else { changed };
                        for r in rects {
                            let r = Rectangle::<i32, Physical>::new(r.loc - region.loc, r.size);
                            p.frame.damage(r.loc.x as u32, r.loc.y as u32, r.size.w as u32, r.size.h as u32);
                        }
                    }
                    let time: Duration = self.screencopy.clock.now().into();
                    let secs = time.as_secs();
                    p.frame.ready((secs >> 32) as u32, secs as u32, time.subsec_nanos());
                }
                Err(err) => {
                    tracing::warn!("screencopy: {err}");
                    p.frame.failed();
                }
            }
        }
    }

    /// Fail the frames waiting (no renderer now); the clients ask again.
    pub fn fail_screencopies(&mut self) {
        for p in std::mem::take(&mut self.screencopy.pending) {
            if p.frame.is_alive() {
                p.frame.failed();
            }
        }
    }
}

/// Draw `elements` (a screen of `size`) and copy its `region` into the
/// client's shm `buffer`, which must be the region's size.
fn copy_part(
    renderer: &mut GlesRenderer,
    buffer: &WlBuffer,
    size: smithay::utils::Size<i32, Physical>,
    region: Rectangle<i32, Physical>,
    elements: &[crate::backend::shot::ShotElement],
) -> Result<(), String> {
    let fits = shm::with_buffer_contents(buffer, |_, _, data| {
        data.width == region.size.w
            && data.height == region.size.h
            && data.stride >= region.size.w * 4
            && matches!(data.format, wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888)
    });
    if !matches!(fits, Ok(true)) {
        return Err("the buffer isn't the frame's size or format".into());
    }
    let rgba = render_rgba(renderer, size, elements)?;
    let full_row = size.w as usize * 4;
    let row = region.size.w as usize * 4;
    let x0 = region.loc.x as usize * 4;
    shm::with_buffer_contents_mut(buffer, |ptr, len, data| {
        let (offset, stride) = (data.offset as usize, data.stride as usize);
        if offset + stride * (region.size.h as usize - 1) + row > len {
            return Err("the buffer is too small".to_string());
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
    .map_err(|err| format!("buffer access: {err:?}"))?
}
