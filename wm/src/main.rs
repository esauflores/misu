use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::{calloop::EventLoop, wayland_server::Display};
use wm::{Command, Config, input::Action, ipc, state::State};

fn main() -> Result<std::process::ExitCode, Box<dyn std::error::Error>> {
    let config = match Config::from_args(std::env::args().skip(1)) {
        Ok(Command::Run(config)) => *config,
        Ok(Command::Msg(words)) => std::process::exit(ipc::client(&words)),
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    init_logging();
    realtime();

    let mut event_loop: EventLoop<State> = EventLoop::try_new()?;
    let display: Display<State> = Display::new()?;
    let mut state = State::new(&mut event_loop, display, config);

    let _backend = match state.config.backend {
        wm::Backend::Winit => {
            wm::backend::winit::init(&mut event_loop, &mut state)?;
            None
        }
        wm::Backend::Drm => Some(wm::backend::udev::init(&mut event_loop, &mut state)?),
    };
    let ipc_path = ipc::listen(&mut event_loop, &state.socket_name)?;

    // Children connect to us, not to the host, and can drive us.
    // Safety: still single-threaded here.
    unsafe {
        std::env::set_var("WAYLAND_DISPLAY", &state.socket_name);
        std::env::set_var(ipc::ENV, &ipc_path);
    }
    // X11 apps, and `DISPLAY` for children.
    state.start_xwayland();
    tracing::info!(
        "listening on {:?}, control socket {}, {} seats",
        state.socket_name,
        ipc_path.display(),
        state.seats.list.len()
    );

    let startup = state.config.startup.iter().chain(&state.config.command).cloned().collect::<Vec<_>>();
    for command in startup {
        state.run(0, Action::Spawn(command));
    }
    state.restore_session();

    // After each turn, tell subscribers what changed and send clients what
    // the turn queued for them. Waiting for the next drawn frame instead
    // delivers input in bursts: Chromium then times touchpad scrolls at about
    // 0 ms apart and flings far when the fingers lift.
    //
    // Subscribers hear at most once a frame, and the session file is written
    // at most once a second: both build JSON of everything, and the loop
    // turns hundreds of times a second (each commit, each input event). A
    // skipped turn leaves a timer that wakes the loop for the last change.
    let mut published = Instant::now() - PUBLISH_GAP;
    let mut saved = Instant::now() - SAVE_GAP;
    let woken = Rc::new(Cell::new(None::<Instant>));
    event_loop.run(None, &mut state, |state| {
        let now = Instant::now();
        let mut due = None::<Instant>;
        if now >= published + PUBLISH_GAP {
            state.publish();
            published = now;
        } else {
            due = Some(published + PUBLISH_GAP);
        }
        if now >= saved + SAVE_GAP {
            state.save_session();
            saved = now;
        } else {
            due = Some(due.map_or(saved + SAVE_GAP, |d| d.min(saved + SAVE_GAP)));
        }
        let _ = state.display_handle.flush_clients();
        let Some(due) = due else { return };
        if woken.get().is_none_or(|at| at > due) {
            woken.set(Some(due));
            let woken = woken.clone();
            let _ = state.loop_handle.insert_source(Timer::from_deadline(due), move |_, _, _| {
                if woken.get() == Some(due) {
                    woken.set(None);
                }
                TimeoutAction::Drop
            });
        }
    })?;
    state.save_session();
    let _ = std::fs::remove_file(&ipc_path);
    Ok(std::process::ExitCode::from(if state.restart { wm::RESTART_EXIT } else { 0 }))
}

/// The least time between two event batches to subscribers, and two writes
/// of the session file.
const PUBLISH_GAP: Duration = Duration::from_millis(16);
const SAVE_GAP: Duration = Duration::from_secs(1);

/// Realtime priority for wm's thread, from rtkit (as mutter's KMS thread):
/// with agents' apps keeping every CPU busy, a normal thread was taken off
/// the CPU for ~10 ms in the middle of a draw and missed the refresh (97% of
/// its time off the CPU was spent waiting for one, 2026-12-02). wm blocks
/// for each frame, so it needs little; `RLIMIT_RTTIME` (rtkit's condition)
/// kills it if it ever spins 200 ms without blocking, and misu-session
/// starts it again. rtkit resets it on fork, so apps don't get it.
fn realtime() {
    const RTTIME_US: u64 = 200_000;
    let limit = libc::rlimit { rlim_cur: RTTIME_US, rlim_max: RTTIME_US };
    // Safety: a valid rlimit for this process.
    if unsafe { libc::setrlimit(libc::RLIMIT_RTTIME, &limit) } != 0 {
        return tracing::warn!("no realtime priority: {}", std::io::Error::last_os_error());
    }
    let pid = std::process::id().to_string();
    let asked = std::process::Command::new("busctl")
        .args(["--system", "call", "org.freedesktop.RealtimeKit1", "/org/freedesktop/RealtimeKit1"])
        .args(["org.freedesktop.RealtimeKit1", "MakeThreadRealtimeWithPID", "ttu", &pid, &pid, "10"])
        .stdout(std::process::Stdio::null())
        .output();
    match asked {
        Ok(out) if out.status.success() => tracing::info!("realtime priority 10, from rtkit"),
        Ok(out) => tracing::warn!("no realtime priority: {}", String::from_utf8_lossy(&out.stderr).trim()),
        Err(err) => tracing::warn!("no realtime priority: busctl: {err}"),
    }
}

fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}
