//! Apps back after wm restarts or crashes. With `--session FILE`, wm keeps
//! FILE listing the apps that have windows in columns: each app's command
//! line and working directory (from `/proc`, read as it connects), the seat
//! that launched it, and where its first window is: the screen's identity,
//! the workspace's number (0 the AI workspace) and the column. With
//! `--restore` too, it starts them again first, each as the seat that had
//! it, and puts its first window back in its place.
//!
//! ```json
//! [{"command": ["foot"], "cwd": "/home/me", "seat": 0, "screen": "BOE 0x0bca",
//!   "number": 2, "column": 0, "fullscreen": false}]
//! ```
//!
//! One entry per process: an app with several windows (a browser) comes
//! back once, as it would started by hand. Dialogs aren't listed, nor X11
//! apps (xwayland-satellite is their client).

use std::{collections::HashMap, path::PathBuf, time::Duration};

use serde_json::{Value, json};
use smithay::{desktop::Window, reexports::wayland_server::Resource};

use crate::state::{ClientState, LAUNCH_ENV, State, WorkspaceId};

/// What started a client: its command line and working directory.
#[derive(Debug, Clone, PartialEq)]
pub struct App {
    pub command: Vec<String>,
    pub cwd: PathBuf,
}

impl App {
    /// Process `pid`'s, if it has a command line (kernel threads don't).
    pub fn of_pid(pid: u32) -> Option<App> {
        let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        let command: Vec<String> = cmdline
            .split(|&b| b == 0)
            .filter(|a| !a.is_empty())
            .map(|a| String::from_utf8_lossy(a).into_owned())
            .collect();
        let cwd = std::fs::read_link(format!("/proc/{pid}/cwd")).unwrap_or_default();
        let command = unjoin(command);
        (!command.is_empty()).then_some(App { command, cwd })
    }
}

/// Chromium-based apps (Brave) rewrite their `/proc` command line as one
/// string, arguments joined by spaces, so a lone word with spaces that names
/// no file is split back into them. An argument with its own spaces is lost
/// that way, but the app starts again.
pub fn unjoin(command: Vec<String>) -> Vec<String> {
    match command.as_slice() {
        [joined] if joined.contains(' ') && !std::path::Path::new(joined).exists() => {
            joined.split_whitespace().map(String::from).collect()
        }
        _ => command,
    }
}

/// Where a restored app's first window goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub screen: String,
    pub number: usize,
    pub column: usize,
    pub fullscreen: bool,
}

/// One app in the session file.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub app: App,
    pub seat: usize,
    pub place: Place,
}

impl Entry {
    pub fn to_json(&self) -> Value {
        json!({
            "command": self.app.command, "cwd": self.app.cwd, "seat": self.seat,
            "screen": self.place.screen, "number": self.place.number,
            "column": self.place.column, "fullscreen": self.place.fullscreen,
        })
    }

    pub fn from_json(v: &Value) -> Option<Entry> {
        let command: Vec<String> =
            v["command"].as_array()?.iter().map(|a| a.as_str().map(String::from)).collect::<Option<_>>()?;
        // Files written before `unjoin` hold Brave's joined line.
        let command = unjoin(command);
        if command.is_empty() {
            return None;
        }
        let number = |k: &str| v[k].as_u64().map(|n| n as usize);
        Some(Entry {
            app: App { command, cwd: PathBuf::from(v["cwd"].as_str().unwrap_or_default()) },
            seat: number("seat")?,
            place: Place {
                screen: v["screen"].as_str()?.to_owned(),
                number: number("number")?,
                column: number("column")?,
                fullscreen: v["fullscreen"].as_bool().unwrap_or(false),
            },
        })
    }
}

/// The entries in a session file's text; whatever doesn't read as one is
/// left out.
pub fn parse(text: &str) -> Vec<Entry> {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v.as_array().map(|list| list.iter().filter_map(Entry::from_json).collect()))
        .unwrap_or_default()
}

/// The session file wm keeps, and what it wrote last.
#[derive(Default)]
pub struct Session {
    written: Option<String>,
    /// Restored apps by the pid wm started, until each connects.
    places: HashMap<u32, Place>,
    /// Restored apps whose window hasn't shown yet.
    pending: usize,
}

/// How long wm waits for restored apps' windows before it writes the
/// session file again without the ones still missing.
const RESTORE_WAIT: Duration = Duration::from_secs(30);

/// A restored window's column, for the ones restored after it.
struct RestoredColumn(usize);

impl State {
    /// Start the apps the session file lists (`--restore`).
    pub fn restore_session(&mut self) {
        let Some(path) = self.config.flags.session.clone().filter(|_| self.config.flags.restore) else { return };
        let entries = std::fs::read_to_string(&path).map(|t| parse(&t)).unwrap_or_default();
        tracing::info!("restoring {} apps from {}", entries.len(), path.display());
        for entry in entries {
            let seat = entry.seat.min(self.seats.list.len() - 1);
            let mut command = std::process::Command::new(&entry.app.command[0]);
            crate::state::own_session(&mut command);
            command.args(&entry.app.command[1..]).env(LAUNCH_ENV, seat.to_string());
            if entry.app.cwd.is_dir() {
                command.current_dir(&entry.app.cwd);
            }
            match command.spawn() {
                Ok(mut child) => {
                    self.note_spawn(child.id(), seat);
                    self.session.places.insert(child.id(), entry.place);
                    self.session.pending += 1;
                    drop(std::thread::spawn(move || child.wait()));
                }
                Err(err) => tracing::warn!("couldn't restore {:?}: {err}", entry.app.command),
            }
        }
    }

    /// Where process `pid` (or the nearest ancestor wm restored) goes, once.
    pub(crate) fn take_place(&mut self, mut pid: u32) -> Option<Place> {
        for _ in 0..32 {
            if let Some(place) = self.session.places.remove(&pid) {
                return Some(place);
            }
            pid = crate::state::parent_pid(pid).filter(|&p| p > 1)?;
        }
        None
    }

    /// A restored app's first window: its workspace and column, taking the
    /// place off its client so the app's next windows open as usual.
    pub(crate) fn restored_place(&mut self, window: &Window) -> Option<(WorkspaceId, usize, bool)> {
        let client = window.toplevel()?.wl_surface().client()?;
        let place = client.get_data::<ClientState>()?.place.lock().unwrap().take()?;
        self.session.pending = self.session.pending.saturating_sub(1);
        let screen = self.connected.iter().copied().find(|s| self.screens[s].identity == place.screen);
        let ws = match place.number {
            0 => self.ai_workspace?,
            n => self.nth_on(screen.or_else(|| self.connected.first().copied())?, n - 1),
        };
        window.user_data().insert_if_missing(|| RestoredColumn(place.column));
        // Before the first restored window with a later column, if any.
        let index = self.workspaces[&ws]
            .windows()
            .take_while(|w| w.user_data().get::<RestoredColumn>().is_some_and(|c| c.0 < place.column))
            .count();
        Some((ws, index, place.fullscreen))
    }

    /// The session's apps now, in the file's order: by screen, workspace and
    /// column.
    fn session_entries(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        let mut seen = Vec::new();
        for &screen in &self.connected {
            let s = &self.screens[&screen];
            let numbered = self.numbered_workspaces(screen).enumerate().map(|(i, ws)| (i + 1, ws));
            let ai = self.ai_workspace.filter(|ws| s.workspaces.contains(ws)).map(|ws| (0, ws));
            for (number, ws) in numbered.chain(ai) {
                let workspace = &self.workspaces[&ws];
                for (column, window) in workspace.windows().filter(|w| !workspace.is_floating(w)).enumerate() {
                    let Some(client) = window.toplevel().and_then(|t| t.wl_surface().client()) else { continue };
                    let Some(data) = client.get_data::<ClientState>() else { continue };
                    let Some(Some(app)) = data.app.get() else { continue };
                    if seen.contains(&client.id()) || app.command[0].ends_with("xwayland-satellite") {
                        continue;
                    }
                    seen.push(client.id());
                    let seat = data.seat.get().copied().flatten().unwrap_or(0);
                    let place = Place {
                        screen: s.identity.clone(),
                        number,
                        column,
                        fullscreen: workspace.is_fullscreen(window),
                    };
                    entries.push(Entry { app: app.clone(), seat, place });
                }
            }
        }
        entries
    }

    /// Write the session file if the apps or their places changed (after
    /// each turn of the event loop). Through a temporary file, so a crash
    /// mid-write leaves the last one whole.
    pub fn save_session(&mut self) {
        let Some(path) = self.config.flags.session.clone() else { return };
        // Not while restored apps are still coming (for a while), nor with
        // no screen, when there is nowhere to be: keep what is there.
        let restoring = self.session.pending > 0 && self.start_time.elapsed() < RESTORE_WAIT;
        if restoring || self.connected.is_empty() {
            return;
        }
        let text = Value::Array(self.session_entries().iter().map(Entry::to_json).collect()).to_string();
        if self.session.written.as_ref() == Some(&text) {
            return;
        }
        let tmp = path.with_extension("tmp");
        let written = std::fs::write(&tmp, &text).and_then(|()| std::fs::rename(&tmp, &path));
        match written {
            Ok(()) => self.session.written = Some(text),
            Err(err) => {
                tracing::warn!("couldn't write {}: {err}", path.display());
                // Not again each turn.
                self.session.written = Some(text);
            }
        }
    }
}
