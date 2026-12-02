//! Backends and drawing: nested in a window (`winit`) or on a VT (`udev`),
//! client dmabufs, and the scene they draw (`shot`). What both backends do
//! after a frame is here.

pub mod dmabuf;
pub mod shot;
pub mod udev;
pub mod winit;

use std::time::{Duration, Instant};

use smithay::{
    backend::{drm::DrmNode, egl::EGLDevice, renderer::gles::GlesRenderer},
    output::Output,
};

use crate::state::{ScreenId, State};

pub(crate) const BACKGROUND: [f32; 4] = [0.08, 0.08, 0.1, 1.0];

/// Frame pacing on real screens, for `wm msg stats`: the frames shown, the
/// refreshes between consecutive ones (1 is on time; more is a refresh
/// missed while drawing), how long a frame took to draw, and how long an
/// app's commit took to reach the screen. Gaps over `IDLE` refreshes are idle
/// time, not misses, and so is any gap before a frame drawn at once rather
/// than paced by the flip before. Two spans: since the last `stats` (which
/// starts it over, unless it only peeks) and the last minute, always kept.
#[derive(Debug, Default)]
pub struct FrameStats {
    window: Window,
    born: Option<Instant>,
    /// One per second of the last minute, oldest first.
    recent: std::collections::VecDeque<(u64, Window)>,
}

/// The numbers over one span.
#[derive(Debug, Default, Clone)]
struct Window {
    since: Option<Instant>,
    frames: u64,
    gaps: [u64; 4],
    draws: u64,
    draw: Duration,
    draw_max: Duration,
    latency: Duration,
    latency_max: Duration,
    latencies: u64,
    misses: Vec<Drawn>,
}

/// How a frame meant for the next refresh was drawn: how long after its
/// time the draw started (unset: drawn at once, on a commit or input), how
/// long it took (and how much of that wm's thread ran: less means the CPU
/// was busy with others), and when it was ready, from the flip before.
#[derive(Debug, Clone, Copy)]
pub struct Drawn {
    pub late: Option<Duration>,
    pub took: Duration,
    pub cpu: Duration,
    /// Of the rest, how long it waited for a CPU (the rest it was blocked).
    pub queued: Duration,
    pub ready: Option<Duration>,
}

/// How long wm's thread has waited on a run queue for a CPU.
pub fn thread_queued() -> Duration {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    Duration::from_nanos(text.split_whitespace().nth(1).and_then(|n| n.parse().ok()).unwrap_or(0))
}

/// CPU time wm's thread has run.
pub fn thread_cpu() -> Duration {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // Safety: a valid timespec to write.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32)
}

impl Window {
    fn shown(&mut self, gap: Option<u32>, latency: Option<Duration>) {
        self.since.get_or_insert_with(Instant::now);
        self.frames += 1;
        if let Some(gap @ 1..=FrameStats::IDLE) = gap {
            self.gaps[gap.min(4) as usize - 1] += 1;
        }
        if let Some(latency) = latency {
            self.latency += latency;
            self.latency_max = self.latency_max.max(latency);
            self.latencies += 1;
        }
    }

    fn drew(&mut self, took: Duration) {
        self.draws += 1;
        self.draw += took;
        self.draw_max = self.draw_max.max(took);
    }

    fn missed(&mut self, drawn: Drawn) {
        if self.misses.len() < 32 {
            self.misses.push(drawn);
        }
    }

    fn add(&mut self, other: &Window) {
        self.frames += other.frames;
        for (gap, n) in self.gaps.iter_mut().zip(other.gaps) {
            *gap += n;
        }
        self.draws += other.draws;
        self.draw += other.draw;
        self.draw_max = self.draw_max.max(other.draw_max);
        self.latency += other.latency;
        self.latency_max = self.latency_max.max(other.latency_max);
        self.latencies += other.latencies;
        for miss in &other.misses {
            self.missed(*miss);
        }
    }

    fn json(&self, seconds: f64) -> serde_json::Value {
        let ms = |d: Duration| (d.as_secs_f64() * 10_000.0).round() / 10.0;
        let avg = |sum: Duration, n: u64| if n > 0 { ms(sum / n as u32) } else { 0.0 };
        serde_json::json!({
            "seconds": (seconds * 10.0).round() / 10.0,
            "frames": self.frames,
            "fps": if seconds > 0.0 { (self.frames as f64 / seconds * 10.0).round() / 10.0 } else { 0.0 },
            "gaps": {"1": self.gaps[0], "2": self.gaps[1], "3": self.gaps[2], "4+": self.gaps[3]},
            "draw_ms": {"avg": avg(self.draw, self.draws), "max": ms(self.draw_max)},
            "commit_to_screen_ms": {"avg": avg(self.latency, self.latencies), "max": ms(self.latency_max)},
            "misses": self.misses.iter().map(|m| serde_json::json!({
                "late_ms": m.late.map(ms),
                "draw_ms": ms(m.took),
                "cpu_ms": ms(m.cpu),
                "queued_ms": ms(m.queued),
                "ready_ms": m.ready.map(ms),
            })).collect::<Vec<_>>(),
        })
    }
}

impl FrameStats {
    const IDLE: u32 = 8;
    const MINUTE: u64 = 60;

    /// This second's bucket of the last minute, dropping older ones.
    fn second(&mut self) -> &mut Window {
        let now = self.born.get_or_insert_with(Instant::now).elapsed().as_secs();
        while self.recent.front().is_some_and(|(at, _)| at + Self::MINUTE <= now) {
            self.recent.pop_front();
        }
        if self.recent.back().is_none_or(|(at, _)| *at != now) {
            self.recent.push_back((now, Window::default()));
        }
        &mut self.recent.back_mut().unwrap().1
    }

    /// A frame reached the screen `gap` refreshes after the last one shown
    /// there, with the first commit it showed made at `committed`.
    pub fn shown(&mut self, gap: Option<u32>, committed: Option<Instant>) {
        let latency = committed.map(|at| at.elapsed());
        self.window.shown(gap, latency);
        self.second().shown(gap, latency);
    }

    /// A frame was drawn and queued, taking `took`.
    pub fn drew(&mut self, took: Duration) {
        self.window.drew(took);
        self.second().drew(took);
    }

    /// A frame drawn for the next refresh missed it; the first few are kept.
    pub fn missed(&mut self, drawn: Drawn) {
        self.window.missed(drawn);
        self.second().missed(drawn);
    }

    /// The numbers since the last `stats`, starting over unless `peek`, and
    /// over the last minute.
    pub fn take(&mut self, peek: bool) -> serde_json::Value {
        let window = if peek { self.window.clone() } else { std::mem::take(&mut self.window) };
        let seconds = window.since.map_or(0.0, |since| since.elapsed().as_secs_f64());
        self.second();
        let mut minute = Window::default();
        for (_, second) in &self.recent {
            minute.add(second);
        }
        let uptime = self.born.map_or(0, |born| born.elapsed().as_secs());
        let mut json = window.json(seconds);
        json["last_minute"] = minute.json(uptime.min(Self::MINUTE) as f64);
        json
    }
}

/// When to draw a screen's next frame while it flips every refresh: just
/// before the refresh, leaving the time a draw takes (the slowest recent one)
/// plus a margin, so app updates that come during the refresh still make it.
/// Each frame that misses its refresh anyway leaves 1 ms more, given back
/// after 10 s without one.
#[derive(Debug, Default)]
pub struct DrawClock {
    draw: Duration,
    extra: Duration,
    clean: u32,
}

impl DrawClock {
    // 3 ms, as cosmic-comp: the GPU finishes after the CPU part `drew` sees.
    const MARGIN: Duration = Duration::from_millis(3);
    const STEP: Duration = Duration::from_millis(1);
    const FORGIVE: u32 = 600;

    /// A frame took `took` to draw, from building it to the GPU finishing.
    pub fn drew(&mut self, took: Duration) {
        self.draw = took.max(self.draw.mul_f32(0.95));
    }

    /// A frame drawn for the next refresh showed on it, or `missed` it.
    pub fn shown(&mut self, missed: bool) {
        if missed {
            self.extra += Self::STEP;
            self.clean = 0;
        } else {
            self.clean += 1;
            if self.clean >= Self::FORGIVE {
                self.clean = 0;
                self.extra = self.extra.saturating_sub(Self::STEP);
            }
        }
    }

    /// The time left for drawing before a refresh, at most half of it.
    pub fn budget(&self, period: Duration) -> Duration {
        (self.draw + Self::MARGIN + self.extra).clamp(Duration::from_millis(2), period / 2)
    }
}

/// The render node `renderer` draws on, for dmabuf feedback.
fn render_node(renderer: &GlesRenderer) -> Option<DrmNode> {
    EGLDevice::device_for_display(renderer.egl_context().display())
        .and_then(|device| device.try_get_render_node())
        .ok()
        .flatten()
}

/// The least time between frame callbacks for a window no screen shows, on a
/// seat's workspace and elsewhere.
const HIDDEN_SEATED_FRAME: Duration = Duration::from_millis(100);
const HIDDEN_FRAME: Duration = Duration::from_millis(995);

impl State {
    /// Frame callbacks for what the screens `shown` picks show, and (for
    /// `None`) the windows no screen shows, which use `fallback`.
    fn send_frames(&self, fallback: &Output, shown: impl Fn(Option<ScreenId>) -> bool) {
        let elapsed = self.start_time.elapsed();
        for window in self.live_windows() {
            let screen = self.workspace_of(window).and_then(|ws| self.screen_of(ws));
            if !shown(screen) {
                continue;
            }
            let output = screen.map_or(fallback, |id| &self.screens[&id].output);
            // No screen shows it: far fewer frames, as niri (which sends
            // none). A seat's workspace (the agent's) keeps 10 a second, so
            // pages and apps an agent drives there still move on; others 1.
            let throttle = screen.is_none().then(|| {
                let seated =
                    self.workspace_of(window).is_some_and(|ws| self.seats.list.iter().any(|s| s.workspace == ws));
                if seated { HIDDEN_SEATED_FRAME } else { HIDDEN_FRAME }
            });
            window.send_frame(output, elapsed, throttle, |_, _| Some(output.clone()));
        }
        self.layers_frame(elapsed, &shown);
        self.lock_frame(elapsed, &shown);
    }

    /// After drawing: spaces refreshed, closed popups gone, clients told.
    fn after_frame(&mut self) {
        for screen in self.screens.values_mut() {
            screen.space.refresh();
        }
        self.popups.cleanup();
        let _ = self.display_handle.flush_clients();
    }
}
