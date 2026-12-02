//! The control socket: one command per connection, one JSON line back.
//!
//! ```text
//! wm msg tree
//! wm msg focus right
//! wm msg seat 1 click 300 200
//! ```
//!
//! It is `$XDG_RUNTIME_DIR/wm.<wayland socket>.sock`, and its path is in
//! `$WM_SOCK` for everything started inside the compositor, which `wm msg`
//! reads. The server never reads `WM_SOCK`: a wm started inside another
//! would take the outer one's socket.
//!
//! `wm msg subscribe` keeps its connection open, for a bar or a script that
//! waits. After `{"ok":true}` it gets the current state as `new` events, then
//! one JSON line for each change, whoever made it (a key, another seat, an
//! app, `wm msg`):
//!
//! ```text
//! {"event":"seat","change":"change","id":1,"workspace":4,"number":2,"focus":7,…}
//! {"event":"window","change":"new","id":9,"app_id":"foot","title":"~","workspace":4}
//! {"event":"window","change":"gone","id":9}
//! {"event":"screen","change":"change","id":2,"connected":false,…}
//! ```
//!
//! After each turn of the event loop, the state is summed up and compared
//! with the last summary, so no change can be missed and none is announced
//! twice. A subscriber that doesn't keep up (its socket buffer full) is
//! dropped.

pub mod remote;

use std::{
    collections::BTreeMap,
    ffi::OsStr,
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use smithay::{
    backend::input::InputTime,
    desktop::{Window, layer_map_for_output},
    reexports::{
        calloop::{EventLoop, Interest, Mode, PostAction, generic::Generic},
        wayland_protocols::xdg::shell::server::xdg_toplevel::State::Activated,
    },
    wayland::compositor::get_parent,
};

use crate::{
    backend::shot::Shot,
    input::Action,
    layout::Direction,
    state::{FALLBACK_SIZE, Screen, ScreenId, State, WorkspaceId, new_output, window_id, window_info},
};

pub const ENV: &str = "WM_SOCK";

pub const HELP: &str = "[seat N] COMMAND, where COMMAND is one of:
  tree                      windows, workspaces and seats, as JSON
  stats [peek]              frame pacing since the last stats, then starts
                            over (peek: keeps going), and over the last
                            minute: frames, fps, refreshes between frames
                            (1 on time), draw and commit-to-screen times,
                            each miss's timing (DRM only)
  subscribe                 keep the connection: the state, then a JSON
                            line for each change (see src/ipc/mod.rs)
  spawn CMD…                run a command
  close                     close the seat's focused window
  focus left|right          focus the column to the side
  focus first|last          focus the first or last column
  focus previous            back to the window focused before (any workspace)
  move left|right           move the focused column
  workspace N               go to workspace N (1-9, or 0 for the AI workspace)
  move-to-workspace N [follow]
                            send the focused window there (and go with it)
  animations on|off|toggle  for the seat (they show while it's on screen)
  fullscreen [on|off|toggle] the focused window over the whole screen
  pointer X Y               move the seat's pointer
  click [left|right|middle] [X Y]
                            click, after moving there if given
  double-click [BUTTON] [X Y]
  drag X1 Y1 X2 Y2          press at one point, move to the other, release
  scroll DX DY [X Y]        wheel notches (positive: right, down)
  key COMBO                 press and release a combo, like ctrl+shift+t
  type TEXT                 type the rest of the line in the seat's layout
  focus-window ID           go to a window (an id from tree) and focus it
  next-seat                 drive the next seat with the host's input
  busy                      nothing, but counts as the seat's work (for
                            what drives an app around wm: a browser over
                            DevTools); refused while it is paused
  reload                    read the config file again
  screenshot FILE           the seat's view as a PNG, on screen or not
  take-workspace ID         bring a workspace (a floating one, say) to the
                            seat's screen, and go there
  screen-new                add a virtual screen (nothing to see; for tests)
  screen-remove N           unplug screen N: it floats, keeping its workspaces
  screen-add N              plug it back
  quit
  restart                   quit with status 75, for a session that starts
                            wm again on it (apps close, as with quit)
`seat N` (from 0) picks the seat; without it, the one the host drives.";

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Tree,
    /// Frame pacing since the last `stats` and over the last minute
    /// (`FrameStats`); `peek` leaves the first running.
    Stats(bool),
    Help,
    /// Keep the connection open for events.
    Subscribe,
    Action(Action),
    Pointer(f64, f64),
    /// A button, where (if given), and how many times.
    Click(remote::Button, Option<(f64, f64)>, u32),
    Drag((f64, f64), (f64, f64)),
    Scroll((f64, f64), Option<(f64, f64)>),
    Key(String),
    Type(String),
    FocusWindow(u64),
    TakeWorkspace(u64),
    /// A virtual screen (no picture), for tests and off-screen work.
    ScreenNew,
    /// The seat's view, as a PNG, taken with the next frame.
    Screenshot(PathBuf),
    /// Unplug and plug back, as if the monitor were.
    ScreenRemove(u32),
    ScreenAdd(u32),
    /// Nothing, but the seat's work all the same (see `serve`).
    Busy,
    /// Switch a seat off (`Some(true)`), on, or the other way.
    Pause(usize, Option<bool>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub seat: Option<usize>,
    pub command: Command,
}

/// What's left of `line` after its first `words` words and the one space
/// after them (more spaces are the text's own).
fn rest_of_line(line: &str, words: usize) -> &str {
    let mut rest = line.trim_end_matches(['\n', '\r']);
    for _ in 0..words {
        rest = rest.trim_start().split_once(char::is_whitespace).map_or("", |(_, r)| r);
    }
    rest
}

pub fn parse(line: &str) -> Result<Request, String> {
    let mut words: Vec<&str> = line.split_whitespace().collect();
    let mut seat = None;
    if words.first() == Some(&"seat") {
        let n = words.get(1).ok_or("seat needs a number")?;
        seat = Some(n.parse().map_err(|_| format!("bad seat {n}"))?);
        words.drain(..2);
    }
    let (&name, args) = words.split_first().ok_or("no command")?;
    let number = |s: &str| s.parse::<f64>().map_err(|_| format!("bad number {s}"));
    let direction = |args: &[&str]| match args {
        ["left"] => Ok(Direction::Left),
        ["right"] => Ok(Direction::Right),
        _ => Err(format!("{name} takes left or right")),
    };
    let workspace = |args: &[&str]| match args {
        [n] => match n.parse::<usize>() {
            Ok(n @ 1..=9) => Ok(n - 1),
            _ => Err(format!("{name} takes 1-9")),
        },
        _ => Err(format!("{name} takes a workspace number")),
    };
    let command = match name {
        "tree" if args.is_empty() => Command::Tree,
        "stats" if args.is_empty() => Command::Stats(false),
        "stats" if args == ["peek"] => Command::Stats(true),
        "subscribe" if args.is_empty() => Command::Subscribe,
        "help" => Command::Help,
        "spawn" if !args.is_empty() => Command::Action(Action::Spawn(args.join(" "))),
        "close" => Command::Action(Action::Close),
        "focus" => Command::Action(match args {
            ["first"] => Action::FocusEnd(false),
            ["last"] => Action::FocusEnd(true),
            ["previous"] => Action::FocusPrevious,
            _ => Action::Focus(
                direction(args).map_err(|_| "focus takes left, right, first, last or previous".to_string())?,
            ),
        }),
        "move" => Command::Action(Action::Move(direction(args)?)),
        "workspace" if args == ["0"] => Command::Action(Action::AiWorkspace),
        "workspace" => Command::Action(Action::Workspace(workspace(args)?)),
        "move-to-workspace" => Command::Action(match args {
            [n, "follow"] => Action::MoveToWorkspace(workspace(&[n])?, true),
            _ => Action::MoveToWorkspace(workspace(args)?, false),
        }),
        "animations" => Command::Action(Action::Animations(on_off(name, args)?)),
        "fullscreen" => Command::Action(Action::Fullscreen(on_off(name, args)?)),
        "pointer" => match args {
            [x, y] => Command::Pointer(number(x)?, number(y)?),
            _ => return Err("pointer takes X Y".into()),
        },
        "click" | "double-click" => {
            let count = if name == "click" { 1 } else { 2 };
            let (button, rest) =
                match args.split_first().and_then(|(word, rest)| Some((remote::Button::parse(word)?, rest))) {
                    Some(found) => found,
                    None => (remote::Button::Left, args),
                };
            let at = match rest {
                [] => None,
                [x, y] => Some((number(x)?, number(y)?)),
                _ => return Err(format!("{name} takes [left|right|middle] [X Y]")),
            };
            Command::Click(button, at, count)
        }
        "drag" => match args {
            [x1, y1, x2, y2] => Command::Drag((number(x1)?, number(y1)?), (number(x2)?, number(y2)?)),
            _ => return Err("drag takes X1 Y1 X2 Y2".into()),
        },
        "scroll" => match args {
            [dx, dy] => Command::Scroll((number(dx)?, number(dy)?), None),
            [dx, dy, x, y] => Command::Scroll((number(dx)?, number(dy)?), Some((number(x)?, number(y)?))),
            _ => return Err("scroll takes DX DY [X Y]".into()),
        },
        "key" => match args {
            [combo] => Command::Key(combo.to_string()),
            _ => return Err("key takes one combo, like ctrl+shift+t".into()),
        },
        // The rest of the line as it is, spaces and all.
        "type" => Command::Type(rest_of_line(line, if seat.is_some() { 3 } else { 1 }).to_string()),
        "focus-window" => match args {
            [id] => Command::FocusWindow(id.parse().map_err(|_| format!("bad window id {id}"))?),
            _ => return Err("focus-window takes a window id".into()),
        },
        "next-seat" => Command::Action(Action::NextSeat),
        "busy" if args.is_empty() => Command::Busy,
        "pause" => match args.split_first() {
            Some((n, rest)) => Command::Pause(n.parse().map_err(|_| format!("bad seat {n}"))?, on_off(name, rest)?),
            None => return Err("pause takes a seat number".into()),
        },
        "reload" if args.is_empty() => Command::Action(Action::Reload),
        "take-workspace" => match args {
            [id] => Command::TakeWorkspace(id.parse().map_err(|_| format!("bad workspace id {id}"))?),
            _ => return Err("take-workspace takes a workspace id".into()),
        },
        "screenshot" => match args {
            // `wm msg` makes it absolute: wm's working directory isn't the caller's.
            [path] if Path::new(path).is_absolute() => Command::Screenshot(PathBuf::from(path)),
            [_] => return Err("screenshot takes an absolute path".into()),
            _ => return Err("screenshot takes a file".into()),
        },
        "screen-new" if args.is_empty() => Command::ScreenNew,
        "screen-remove" | "screen-add" => {
            let [id] = args else { return Err(format!("{name} takes a screen number")) };
            let id = id.parse().map_err(|_| format!("bad screen {id}"))?;
            if name == "screen-remove" { Command::ScreenRemove(id) } else { Command::ScreenAdd(id) }
        }
        "quit" => Command::Action(Action::Quit),
        "restart" => Command::Action(Action::Restart),
        _ => return Err(format!("unknown command: {}", words.join(" "))),
    };
    Ok(Request { seat, command })
}

/// `on`, `off`, or `toggle` (also nothing) for command `name`.
fn on_off(name: &str, args: &[&str]) -> Result<Option<bool>, String> {
    match args {
        ["on"] => Ok(Some(true)),
        ["off"] => Ok(Some(false)),
        ["toggle"] | [] => Ok(None),
        _ => Err(format!("{name} takes on, off or toggle")),
    }
}

/// How long after the click on the bar its `pause` may come.
pub const PAUSE_CLICK: Duration = Duration::from_secs(3);

/// How long a client has to send its command, and to take the reply.
pub const TIMEOUT: Duration = Duration::from_millis(500);
/// The longest command line.
pub const MAX_LINE: usize = 4096;

/// The socket's path, named after the Wayland socket.
fn path(wayland_socket: &OsStr) -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    dir.join(format!("wm.{}.sock", wayland_socket.to_string_lossy()))
}

pub fn listen(event_loop: &mut EventLoop<State>, wayland_socket: &OsStr) -> std::io::Result<PathBuf> {
    let path = path(wayland_socket);
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;
    event_loop
        .handle()
        .insert_source(Generic::new(listener, Interest::READ, Mode::Level), |_, listener, state| {
            while let Ok((stream, _)) = listener.accept() {
                if let Err(err) = serve(state, stream) {
                    tracing::debug!("control socket: {err}");
                }
            }
            Ok(PostAction::Continue)
        })
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(path)
}

/// One command (or a subscription, kept). The compositor waits for it, so a
/// client gets `TIMEOUT` in all to send it and as long to take the reply.
fn serve(state: &mut State, stream: UnixStream) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    let line = read_request(&stream)?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let (seat, command) = match parse(&line).and_then(|r| Ok((state.seat_index(r.seat)?, r.command))) {
        Ok(request) => request,
        Err(error) => return reply(&stream, Err(error)),
    };
    // What only looks, for a paused seat too; the rest counts as its work.
    if !matches!(command, Command::Tree | Command::Stats(_) | Command::Help | Command::Subscribe) {
        if state.seats[seat].paused {
            return reply(
                &stream,
                Err(format!("seat {seat} is paused: another seat switched it off; wait until it is switched on again")),
            );
        }
        state.seats[seat].commands += 1;
    }
    match command {
        Command::Subscribe => {
            reply(&stream, Ok(Value::Null))?;
            state.subscribe(stream);
        }
        // The reply comes with the next frame.
        Command::Screenshot(path) => state.shots.push(Shot { seat, path, stream }),
        // The reply comes when the drag is done.
        Command::Drag(from, to) if !state.is_locked() => {
            state.send_drag(seat, from, to, move |result| drop(reply(&stream, result.map(|()| Value::Null))));
        }
        Command::Pause(..) if !state.pause_allowed(seat, &stream) => {
            reply(&stream, Err("seats are switched off and on only by a click on the bar".into()))?;
        }
        command => reply(&stream, state.handle_request(seat, command))?,
    }
    Ok(())
}

/// Answer a request: `{"ok": true}`, with the `result` if there is one, or
/// the error.
pub fn reply(mut stream: &UnixStream, result: Result<Value, String>) -> std::io::Result<()> {
    let reply = match result {
        Ok(Value::Null) => json!({ "ok": true }),
        Ok(value) => json!({ "ok": true, "result": value }),
        Err(error) => json!({ "ok": false, "error": error }),
    };
    writeln!(stream, "{reply}")
}

/// A line from `stream`, within `TIMEOUT` overall and `MAX_LINE` bytes.
pub fn read_request(mut stream: &UnixStream) -> std::io::Result<String> {
    let deadline = Instant::now() + TIMEOUT;
    let mut line = Vec::new();
    let mut buf = [0; 512];
    while !line.contains(&b'\n') {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        let n = stream.read(&mut buf)?;
        if n == 0 {
            break;
        }
        line.extend_from_slice(&buf[..n]);
        if line.len() > MAX_LINE {
            return Err(std::io::Error::other("command too long"));
        }
    }
    let end = line.iter().position(|&b| b == b'\n').unwrap_or(line.len());
    String::from_utf8(line[..end].to_vec()).map_err(std::io::Error::other)
}

/// `wm msg …`: returns the exit code.
pub fn client(words: &[String]) -> i32 {
    if words.is_empty() || words[0] == "help" {
        println!("{HELP}");
        return if words.is_empty() { 2 } else { 0 };
    }
    let Some(path) = std::env::var_os(ENV) else {
        eprintln!("${ENV} isn't set: run this inside wm, or set it to its control socket");
        return 2;
    };
    // Every line until wm closes: one reply, or with `subscribe`, events.
    let result = (|| -> std::io::Result<bool> {
        let mut stream = UnixStream::connect(&path)?;
        let mut words = words.to_vec();
        // A screenshot's file, from where `wm msg` runs.
        if let Some(i) = words.iter().position(|w| w == "screenshot")
            && let Some(file) = words.get_mut(i + 1)
            && let Ok(absolute) = std::path::absolute(&*file)
        {
            *file = absolute.to_string_lossy().into_owned();
        }
        writeln!(stream, "{}", words.join(" "))?;
        let mut ok = false;
        let mut out = std::io::stdout();
        for (i, line) in BufReader::new(stream).lines().enumerate() {
            let line = line?;
            if i == 0 {
                ok = serde_json::from_str::<Value>(&line).is_ok_and(|v| v["ok"] == true);
            }
            writeln!(out, "{line}")?;
            out.flush()?;
        }
        Ok(ok)
    })();
    match result {
        Ok(ok) => {
            if ok {
                0
            } else {
                1
            }
        }
        Err(err) => {
            eprintln!("{}: {err}", PathBuf::from(path).display());
            1
        }
    }
}

impl State {
    /// The seat a request names, else the one the host drives.
    pub fn seat_index(&self, seat: Option<usize>) -> Result<usize, String> {
        let seat = seat.unwrap_or(self.seats.active);
        if seat >= self.seats.list.len() {
            return Err(format!("no seat {seat}: there are {}", self.seats.list.len()));
        }
        Ok(seat)
    }

    /// Whether `stream` may switch a seat off or on for `seat`: only the
    /// process of the layer surface (the bar) that the seat's hand clicked
    /// a moment ago, or one it started, and once per click. Not a command for
    /// anyone at the socket (an agent): its clicks through the socket don't
    /// count.
    pub fn pause_allowed(&mut self, seat: usize, stream: &UnixStream) -> bool {
        let refused = |why: &str| {
            tracing::debug!("seat{seat}: pause refused: {why}");
            false
        };
        let Some((when, client)) = self.seats.list[seat].hand.take() else {
            return refused("no click on a layer surface");
        };
        if when.elapsed() > PAUSE_CLICK {
            return refused("the click was too long ago");
        }
        let Ok(bar) = self.display_handle.backend_handle().get_client_credentials(client).map(|c| c.pid as u32) else {
            return refused("the clicked client is gone");
        };
        let Ok(cred) = smithay::reexports::rustix::net::sockopt::socket_peercred(stream) else {
            return refused("no peer credentials");
        };
        let mut pid = cred.pid.as_raw_nonzero().get() as u32;
        for _ in 0..32 {
            if pid == bar {
                return true;
            }
            match crate::state::parent_pid(pid) {
                Some(parent) if parent > 1 => pid = parent,
                _ => break,
            }
        }
        refused(&format!("not from the clicked client's process ({bar})"))
    }

    /// A command that replies at once, for `seat`.
    fn handle_request(&mut self, seat: usize, command: Command) -> Result<Value, String> {
        let harmless =
            matches!(command, Command::Tree | Command::Stats(_) | Command::Help | Command::Action(Action::Reload));
        if self.is_locked() && !harmless {
            return Err("the session is locked".into());
        }
        match command {
            Command::Tree => return Ok(self.tree()),
            Command::Stats(peek) => return Ok(self.frame_stats.take(peek)),
            Command::Help => return Ok(Value::String(HELP.into())),
            Command::Subscribe | Command::Screenshot(_) | Command::Drag(..) => {
                return Err("this command takes a connection of its own".into());
            }
            Command::Action(Action::AiWorkspace) => self.show_ai_workspace(seat)?,
            Command::Action(action) => self.run(seat, action),
            Command::Pointer(x, y) => self.pointer_moved(seat, (x, y).into(), InputTime::now()),
            Command::TakeWorkspace(id) => self.take_workspace(seat, WorkspaceId(id))?,
            Command::ScreenNew => {
                // Make `wm`, model `virtual`, and its number as the serial.
                let virtuals = self.screens.values().filter(|s| s.output.physical_properties().model == "virtual");
                let n = 1 + virtuals.count();
                let output = new_output(&format!("VIRTUAL-{n}"), "virtual", &n.to_string(), FALLBACK_SIZE.into());
                return Ok(json!(self.add_screen(output).0));
            }
            Command::ScreenRemove(id) | Command::ScreenAdd(id) if !self.screens.contains_key(&ScreenId(id)) => {
                return Err(format!("no screen {id}"));
            }
            Command::ScreenRemove(id) => self.disconnect(ScreenId(id)),
            Command::ScreenAdd(id) => self.connect(ScreenId(id)),
            Command::Click(button, at, count) => self.send_click(seat, button, at, count),
            Command::Scroll(notches, at) => self.send_scroll(seat, notches, at),
            Command::Key(combo) => self.send_combo(seat, &combo)?,
            Command::Type(text) => self.send_text(seat, &text)?,
            Command::FocusWindow(id) => self.focus_window_id(seat, id)?,
            Command::Busy => {}
            Command::Pause(target, _)
                if target == seat || (self.agent_home(seat).is_some() && self.agent_home(target).is_some()) =>
            {
                return Err("a seat can't pause itself, or switch itself on".into());
            }
            Command::Pause(target, on) => {
                let target = self.seat_index(Some(target))?;
                let (seats, paused) = self.set_paused(target, on);
                tracing::info!("seat{seat}: seats {seats:?} {}", if paused { "paused" } else { "switched on" });
            }
        }
        Ok(Value::Null)
    }

    /// A workspace's number on its screen, with 0 reserved for the agent.
    fn number(&self, ws: WorkspaceId) -> Option<usize> {
        if Some(ws) == self.ai_workspace {
            return Some(0);
        }
        self.screen_of(ws).and_then(|s| self.numbered_workspaces(s).position(|w| w == ws)).map(|i| i + 1)
    }

    // What subscribers hear of a seat, a screen and a window: nothing that
    // moves all the time (pointers, views mid-animation). `tree` adds those.

    fn seat_json(&self, index: usize) -> Value {
        let s = &self.seats[index];
        json!({
            "id": index, "name": s.seat.name(), "active": index == self.seats.active,
            "shown": self.is_shown(index), "animate": s.animate,
            "paused": s.paused, "commands": s.commands,
            "workspace": s.workspace.0, "screen": self.screen_of(s.workspace).map(|s| s.0),
            "number": self.number(s.workspace), "focus": s.focus.as_ref().map(window_id),
        })
    }

    fn screen_json(&self, s: &Screen) -> Value {
        let position = self.connected.iter().position(|&c| c == s.id);
        json!({
            "id": s.id.0, "name": s.output.name(), "identity": s.identity,
            "connected": position.is_some(), "position": position,
            "seat": s.viewer, "active": self.shows(s.id).0,
            "workspaces": self.numbered_workspaces(s.id).map(|w| w.0).collect::<Vec<_>>(),
            "ai_workspace": self.ai_workspace.filter(|w| s.workspaces.contains(w)).map(|w| w.0),
        })
    }

    fn window_json(&self, window: &Window, ws: WorkspaceId) -> Value {
        let (app_id, title) = window_info(window);
        // Its app's process, to tell apart same-titled windows on other seats.
        let pid = window
            .toplevel()
            .and_then(|t| smithay::reexports::wayland_server::Resource::client(t.wl_surface()))
            .and_then(|c| c.get_credentials(&self.display_handle).ok())
            .map(|c| c.pid);
        json!({ "id": window_id(window), "app_id": app_id, "title": title, "pid": pid, "workspace": ws.0, "number": self.number(ws) })
    }

    /// The seats, screens and windows, for `diff`.
    pub fn snapshot(&self) -> Snapshot {
        let seats = (0..self.seats.list.len()).map(|i| (("seat", i as u64), self.seat_json(i)));
        let screens = self.screens.values().map(|s| (("screen", u64::from(s.id.0)), self.screen_json(s)));
        let windows = self
            .workspaces
            .iter()
            .flat_map(|(&id, ws)| ws.windows().map(move |w| (("window", window_id(w)), self.window_json(w, id))));
        seats.chain(screens).chain(windows).collect()
    }

    /// Everything a test or a bar wants to know, as JSON: what subscribers
    /// hear and more. Window rectangles are where they are headed along
    /// their workspace; a seat sees them shifted left by its `view` there.
    pub fn tree(&self) -> Value {
        let now = Instant::now();
        let mut screens: Vec<&Screen> = self.screens.values().collect();
        screens.sort_by_key(|s| s.id);
        let screens: Vec<Value> = screens
            .into_iter()
            .map(|s| {
                let (size, p, area) = (s.size(), s.output.physical_properties(), s.area());
                let map = layer_map_for_output(&s.output);
                let layers: Vec<Value> = map
                    .layers()
                    .map(|l| {
                        let r = map.layer_geometry(l).unwrap_or_default();
                        json!({
                            "namespace": l.namespace(), "layer": format!("{:?}", l.layer()).to_lowercase(),
                            "x": r.loc.x, "y": r.loc.y, "width": r.size.w, "height": r.size.h,
                        })
                    })
                    .collect();
                let more = json!({
                    "make": p.make, "model": p.model, "serial": p.serial_number,
                    "width": size.w, "height": size.h,
                    // What its workspaces get: all but what layers keep.
                    "area": { "x": area.loc.x, "y": area.loc.y, "width": area.size.w, "height": area.size.h },
                    "layers": layers,
                    // What is drawn on it.
                    "windows": s.space.elements_for_output(&s.output).map(window_id).collect::<Vec<_>>(),
                });
                with(self.screen_json(s), more)
            })
            .collect();
        let mut ids: Vec<WorkspaceId> = self.workspaces.keys().copied().collect();
        ids.sort_unstable();
        let workspaces: Vec<Value> = ids
            .into_iter()
            .map(|id| {
                let screen = self.screen_of(id);
                let windows: Vec<Value> = self.workspaces[&id]
                    .targets()
                    .map(|(w, r)| {
                        let more = json!({
                            "x": r.loc.x, "y": r.loc.y, "width": r.size.w, "height": r.size.h,
                            // Over its parent (a dialog), at its own size.
                            "floating": self.workspaces[&id].is_floating(w),
                            "fullscreen": self.workspaces[&id].is_fullscreen(w),
                            "configured": w.toplevel().is_some_and(|t| t.is_initial_configure_sent()),
                            "activated": w.toplevel().is_some_and(|t| t.with_pending_state(|s| s.states.contains(Activated))),
                        });
                        with(self.window_json(w, id), more)
                    })
                    .collect();
                json!({
                    "id": id.0,
                    "screen": screen.map(|s| s.0),
                    "floating": screen.is_none_or(|s| !self.connected.contains(&s)),
                    "number": self.number(id),
                    "windows": windows,
                })
            })
            .collect();
        let seats: Vec<Value> = (0..self.seats.list.len())
            .map(|i| {
                let s = &self.seats[i];
                let pointer = s.seat.get_pointer().unwrap();
                let p = pointer.current_location();
                // The window its pointer events go to.
                let over = pointer.current_focus().and_then(|mut surface| {
                    while let Some(parent) = get_parent(&surface) {
                        surface = parent;
                    }
                    self.window_for_surface(&surface).as_ref().map(window_id)
                });
                let ws = &self.workspaces[&s.workspace];
                let more = json!({
                    "index": i, "workspace_number": self.number(s.workspace),
                    "view": ws.view_target(i), "animating": self.is_shown(i) && ws.is_animating(i, now),
                    "pointer": { "x": p.x, "y": p.y, "over": over },
                    // The layer surface with its keyboard, by namespace.
                    "layer_focus": s.layer_focus.as_ref().map(|l| l.namespace().to_owned()),
                    // A menu (popup grab) holds its pointer and keyboard.
                    "grab": pointer.is_grabbed() || s.seat.get_keyboard().is_some_and(|k| k.is_grabbed()),
                });
                with(self.seat_json(i), more)
            })
            .collect();
        json!({
            "wayland_display": self.socket_name.to_string_lossy(),
            "x_display": self.xwayland,
            "locked": self.is_locked(),
            "screens": screens,
            "workspaces": workspaces,
            "seats": seats,
        })
    }

    /// Keep `stream` told about changes, starting with how things are now.
    pub fn subscribe(&mut self, mut stream: UnixStream) {
        self.publish();
        let now = self.snapshot();
        if stream.set_nonblocking(true).is_ok() && send(&mut stream, &diff(&Snapshot::new(), &now)) {
            self.events.subscribers.push(stream);
        }
        self.events.last = now;
    }

    /// Tell the subscribers what changed since the last time.
    pub fn publish(&mut self) {
        if self.events.subscribers.is_empty() {
            return;
        }
        let now = self.snapshot();
        let events = diff(&self.events.last, &now);
        if !events.is_empty() {
            self.events.subscribers.retain_mut(|s| send(s, &events));
        }
        self.events.last = now;
    }
}

/// `base` (an object) with `more`'s fields too.
fn with(mut base: Value, more: Value) -> Value {
    if let (Some(base), Value::Object(more)) = (base.as_object_mut(), more) {
        base.extend(more);
    }
    base
}

/// What a subscriber is told about, keyed by kind and id: each value is an
/// object, and a change to any of its fields is an event.
pub type Snapshot = BTreeMap<(&'static str, u64), Value>;

/// Who `wm msg subscribe`s, and what they were last told.
#[derive(Default)]
pub struct Events {
    subscribers: Vec<UnixStream>,
    last: Snapshot,
}

/// The events that turn `old` into `new`: `new` and `change` carry all of the
/// thing's fields, `gone` only its id.
pub fn diff(old: &Snapshot, new: &Snapshot) -> Vec<Value> {
    let mut events = Vec::new();
    for (&(kind, id), value) in new {
        let change = match old.get(&(kind, id)) {
            Some(before) if before == value => continue,
            Some(_) => "change",
            None => "new",
        };
        events.push(with(json!({ "event": kind, "change": change }), value.clone()));
    }
    for &(kind, id) in old.keys().filter(|key| !new.contains_key(key)) {
        events.push(json!({ "event": kind, "change": "gone", "id": id }));
    }
    events
}

/// Whether all of `events` went out.
fn send(stream: &mut UnixStream, events: &[Value]) -> bool {
    let text: String = events.iter().map(|e| format!("{e}\n")).collect();
    stream.write_all(text.as_bytes()).is_ok()
}
