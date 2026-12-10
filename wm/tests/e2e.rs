//! End to end: wm nested in a headless cage (nothing shows on screen),
//! with foot windows, driven and checked through the control socket.
//!
//! Needs `cage` and `foot` on PATH (skipped otherwise) and a GPU. Leaves a
//! screenshot in target/tmp/e2e/screen.png (and layers.png, with a bar and
//! fuzzel) when `grim` is there, and dialog.png (seat 0's view of a GTK
//! dialog over its window). The layer-shell step needs `quickshell`,
//! and `fuzzel` for its keyboard part.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use serde_json::Value;

mod locker;

const TIMEOUT: Duration = Duration::from_secs(15);

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

/// Kills its process group when dropped, so a failing test leaves nothing.
struct Group(Child);

impl Drop for Group {
    fn drop(&mut self) {
        let _ = Command::new("kill").arg("--").arg(format!("-{}", self.0.id())).status();
        let _ = self.0.wait();
    }
}

fn wait_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(start.elapsed() < TIMEOUT, "timed out waiting for {what}");
        sleep(Duration::from_millis(50));
    }
}

struct Wm {
    sock: PathBuf,
    /// Its runtime dir, which its Wayland socket is in.
    runtime: PathBuf,
}

impl Wm {
    /// Its Wayland display, from its control socket's name.
    fn display(&self) -> String {
        let name = self.sock.file_name().unwrap().to_string_lossy();
        name.strip_prefix("wm.").unwrap().strip_suffix(".sock").unwrap().to_string()
    }

    /// `program`, as a client of wm.
    fn client(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command.env("XDG_RUNTIME_DIR", &self.runtime).env("WAYLAND_DISPLAY", self.display());
        command
    }

    fn try_msg(&self, line: &str) -> Option<Value> {
        let mut stream = UnixStream::connect(&self.sock).ok()?;
        writeln!(stream, "{line}").ok()?;
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply).ok()?;
        serde_json::from_str(&reply).ok()
    }

    fn msg(&self, line: &str) -> Value {
        let reply = self.try_msg(line).unwrap_or_else(|| panic!("no reply to {line}"));
        assert_eq!(reply["ok"], true, "{line}: {reply}");
        reply
    }

    fn tree(&self) -> Value {
        self.msg("tree")["result"].clone()
    }
}

/// The window titled `title`, on any workspace.
/// The window seat `s` focuses, as the tree has it.
fn focused_window(tree: &Value, s: usize) -> Option<Value> {
    let id = focus(tree, s)?;
    tree["workspaces"]
        .as_array()?
        .iter()
        .flat_map(|w| w["windows"].as_array().unwrap())
        .find(|w| w["id"] == id)
        .cloned()
}

fn titled(tree: &Value, title: &str) -> Option<Value> {
    tree["workspaces"]
        .as_array()?
        .iter()
        .flat_map(|ws| ws["windows"].as_array().unwrap().iter())
        .find(|w| w["title"] == title)
        .cloned()
}

/// Whether python3 has GTK 4, for the steps with GTK apps.
fn has_gtk4() -> bool {
    Command::new("python3")
        .args(["-c", "import gi; gi.require_version('Gtk', '4.0'); from gi.repository import Gtk"])
        .status()
        .is_ok_and(|s| s.success())
}

/// The windows of the workspace numbered `number` on the (one) screen.
fn windows(tree: &Value, number: usize) -> Vec<Value> {
    tree["workspaces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["number"] == number)
        .map_or_else(Vec::new, |w| w["windows"].as_array().unwrap().clone())
}

fn number(tree: &Value, s: usize) -> u64 {
    seat(tree, s)["workspace_number"].as_u64().unwrap()
}

fn seat(tree: &Value, seat: usize) -> &Value {
    &tree["seats"][seat]
}

fn focus(tree: &Value, s: usize) -> Option<u64> {
    seat(tree, s)["focus"].as_u64()
}

fn view(tree: &Value, s: usize) -> f64 {
    seat(tree, s)["view"].as_f64().unwrap()
}

fn id_at(tree: &Value, workspace: usize, index: usize) -> u64 {
    windows(tree, workspace)[index]["id"].as_u64().unwrap()
}

/// The center of a window as seat `s` sees it on its screen.
fn center(tree: &Value, s: usize, window: &Value) -> (i64, i64) {
    let n = |k: &str| window[k].as_i64().unwrap();
    (n("x") - view(tree, s) as i64 + n("width") / 2, n("y") + n("height") / 2)
}

/// foot without the user's config, filling its window exactly (not rounded
/// down to whole cells).
const FOOT: &str = "foot --config /dev/null --override resize-by-cells=no";

/// Spawn a foot as seat `s` and wait for its window on that seat's workspace.
fn open_window(wm: &Wm, s: usize) -> u64 {
    launch(wm, s, FOOT)
}

/// Run `command` as seat `s` and wait for its window on that seat's workspace.
fn launch(wm: &Wm, s: usize, command: &str) -> u64 {
    let workspace = number(&wm.tree(), s) as usize;
    let before = windows(&wm.tree(), workspace).len();
    wm.msg(&format!("seat {s} spawn {command}"));
    wait_for("a window", || {
        let tree = wm.tree();
        let ws = windows(&tree, workspace);
        (ws.len() > before && ws.iter().all(|w| w["configured"] == true)).then(|| focus(&tree, s).unwrap())
    })
}

/// Events from `wm msg subscribe` until one `want`s it.
fn next_event(events: &mut BufReader<UnixStream>, want: impl Fn(&Value) -> bool) -> Value {
    loop {
        let mut line = String::new();
        events.read_line(&mut line).expect("an event in time");
        assert!(!line.is_empty(), "the subscription ended");
        let event: Value = serde_json::from_str(&line).unwrap();
        if want(&event) {
            return event;
        }
    }
}

/// The windows drawn on screen `index` (in id order).
fn on_screen(tree: &Value, index: usize) -> Vec<u64> {
    tree["screens"][index]["windows"].as_array().unwrap().iter().map(|w| w.as_u64().unwrap()).collect()
}

/// `pid`'s children that exited and weren't reaped.
fn zombies(pid: u32) -> usize {
    let Ok(entries) = fs::read_dir("/proc") else { return 0 };
    entries
        .filter_map(|e| fs::read_to_string(e.ok()?.path().join("stat")).ok())
        .filter(|stat| {
            let fields: Vec<&str> = stat.rsplit_once(')').map_or(vec![], |(_, rest)| rest.split_whitespace().collect());
            fields.first() == Some(&"Z") && fields.get(1) == Some(&pid.to_string().as_str())
        })
        .count()
}

fn start_host(dir: &Path, runtime: &Path) -> (Group, String) {
    // cage's headless output is 1280x720; wm's window fills it.
    let display_file = dir.join("display");
    let host = Command::new("cage")
        .arg("--")
        .arg("sh")
        .arg("-c")
        .arg(format!("echo \"$WAYLAND_DISPLAY\" > '{}'; exec sleep infinity", display_file.display()))
        .env("XDG_RUNTIME_DIR", runtime)
        .env("WLR_BACKENDS", "headless")
        .env("WLR_LIBINPUT_NO_DEVICES", "1")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .stdout(Stdio::null())
        .stderr(fs::File::create(dir.join("cage.log")).unwrap())
        .process_group(0)
        .spawn()
        .expect("start cage");
    let host = Group(host);
    let display = wait_for("headless cage", || {
        fs::read_to_string(&display_file).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    });
    (host, display)
}

#[test]
fn nested_in_headless_cage() {
    if !on_path("cage") || !on_path("foot") {
        eprintln!("skipped: needs cage and foot");
        return;
    }
    // Run from a wm session, the test and its clients would count as that
    // session's seat 0 apps (wm reads WM_LAUNCH_SEAT from a client and its
    // ancestors, stopping at the first) and see only seat 0, so it runs
    // again with it empty: launched by no seat.
    if std::env::var_os("WM_LAUNCH_SEAT").is_some_and(|v| !v.is_empty()) {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["nested_in_headless_cage", "--exact", "--nocapture", "--test-threads=1"])
            .env("WM_LAUNCH_SEAT", "")
            .status()
            .unwrap();
        assert!(status.success(), "the test, run again with WM_LAUNCH_SEAT empty, failed");
        return;
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("e2e");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // Its own runtime dir, for the sockets.
    let runtime = dir.join("run");
    fs::create_dir(&runtime).unwrap();
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();

    let (_host, host_display) = start_host(&dir, &runtime);
    // A screenshot from the host, for a look.
    let shot = |name: &str| {
        if on_path("grim") {
            let _ = Command::new("grim")
                .arg(dir.join(name))
                .env("XDG_RUNTIME_DIR", &runtime)
                .env("WAYLAND_DISPLAY", &host_display)
                .status();
        }
    };
    // As if wm were started inside another: that one's socket is in
    // $WM_SOCK, and stays its own.
    let outer = dir.join("outer.sock");
    let _outer_listener = UnixListener::bind(&outer).unwrap();
    let log = fs::File::create(dir.join("wm.log")).unwrap();
    let config = dir.join("config.json");
    fs::write(&config, "{}").unwrap();
    let wm_process = Command::new(env!("CARGO_BIN_EXE_wm"))
        // Its own empty config: the default bindings, whatever ~/.config has.
        .args(["--backend", "winit", "--seats", "2", "--config"])
        .arg(&config)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("WAYLAND_DISPLAY", &host_display)
        .env("WM_SOCK", &outer)
        .env("RUST_LOG", "info,wm::backend::dmabuf=trace")
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .process_group(0)
        .spawn()
        .expect("start wm");
    let mut wm_process = Group(wm_process);
    let wm_pid = wm_process.0.id();
    let sock = wait_for("wm's control socket", || {
        fs::read_dir(&runtime).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).find(|p| {
            let name = p.file_name().unwrap().to_string_lossy();
            name.starts_with("wm.") && name.ends_with(".sock")
        })
    });
    assert!(UnixStream::connect(&outer).is_ok(), "the outer socket is untouched");
    let wm = Wm { sock, runtime: runtime.clone() };
    wait_for("wm's control socket", || wm.try_msg("tree"));

    // Start: one screen, number 1, recognized by its make, model and serial;
    // two seats, each on its own workspace there; the first is shown.
    let tree = wm.tree();
    let screens = tree["screens"].as_array().unwrap();
    assert_eq!(screens.len(), 1);
    let screen = &screens[0];
    assert_eq!(screen["id"], 1);
    assert_eq!(screen["identity"], "wm nested 0");
    assert_eq!(screen["name"], "winit");
    assert_eq!(screen["seat"], 0);
    assert_eq!(screen["workspaces"].as_array().unwrap().len(), 2);
    assert_eq!(tree["seats"].as_array().unwrap().len(), 2);
    assert_eq!((number(&tree, 0), number(&tree, 1)), (1, 2));
    assert_ne!(seat(&tree, 0)["workspace"], seat(&tree, 1)["workspace"]);
    assert_eq!((seat(&tree, 0)["shown"].as_bool(), seat(&tree, 1)["shown"].as_bool()), (Some(true), Some(false)));
    let out_w = screen["width"].as_i64().unwrap();
    assert!(out_w > 0);

    // Three windows from seat 0: each gets its focus and is scrolled into view.
    let ids: Vec<u64> = (0..3).map(|_| open_window(&wm, 0)).collect();
    let tree = wm.tree();
    assert_eq!(windows(&tree, 1).iter().map(|w| w["id"].as_u64().unwrap()).collect::<Vec<_>>(), ids);
    assert_eq!(focus(&tree, 0), Some(ids[2]));
    let third = &windows(&tree, 1)[2];
    let x = third["x"].as_i64().unwrap() - view(&tree, 0) as i64;
    assert!(x >= 0 && x + third["width"].as_i64().unwrap() <= out_w, "the newest is in view: {third}");
    assert!(view(&tree, 0) > 0.0);

    layer_shell(&wm, &dir, ids[2], &shot);

    // Seat 1 launches one, through a launcher that forks it off: it still
    // opens on seat 1's workspace, off screen, and nothing changes for seat 0.
    let theirs = launch(&wm, 1, &format!("setsid -f {FOOT}"));
    let tree = wm.tree();
    assert_eq!(windows(&tree, 2).len(), 1);
    assert_eq!(id_at(&tree, 2, 0), theirs);
    assert_eq!(focus(&tree, 1), Some(theirs));
    assert_eq!(focus(&tree, 0), Some(ids[2]));
    assert_eq!(tree["screens"][0]["seat"], 0, "still seat 0's workspace on screen");

    // Seat 1's view, though no screen shows it: its own window, at the left
    // of an otherwise empty workspace. Seat 0's is the screen's.
    let png = dir.join("seat1.png");
    let reply = wm.msg(&format!("seat 1 screenshot {}", png.display()));
    assert_eq!(
        (reply["result"]["width"].as_i64(), reply["result"]["height"].as_i64()),
        (Some(out_w), tree["screens"][0]["height"].as_i64())
    );
    let (w, pixels) = read_png(&png);
    let at = |x: usize, y: usize| &pixels[(y * w + x) * 4..(y * w + x) * 4 + 4];
    let window = &windows(&tree, 2)[0];
    let (cx, cy) = center(&tree, 1, window);
    assert_ne!(
        at(cx as usize, cy as usize),
        at(w - 4, cy as usize),
        "the window is drawn: {:?}",
        at(cx as usize, cy as usize)
    );
    // No title bar of its own (server-side decorations): wm's border, in
    // seat 1's color, just outside it.
    let edge = at(window["x"].as_u64().unwrap() as usize - 1, cy as usize);
    assert!(edge.iter().zip([235, 92, 92, 255]).all(|(&a, b)| a.abs_diff(b) <= 2), "seat 1's border: {edge:?}");
    let beside = at(w - 4, cy as usize);
    let background = [20, 20, 25, 255];
    assert!(beside.iter().zip(background).all(|(&a, b)| a.abs_diff(b) <= 2), "the background beside it: {beside:?}");
    // Rounded: its very corner (the bottom right: seat 1's pointer is at
    // the top left) is cut away, border and all. The corners are
    // squircles, which keep more of the corner than a circle: the window's
    // own last pixel touches the border, so look at the border's (2 px out).
    let corner_at =
        |key: &str, size: &str| (window[key].as_u64().unwrap() + window[size].as_u64().unwrap() - 1 + 2) as usize;
    let corner = at(corner_at("x", "width"), corner_at("y", "height"));
    assert!(corner.iter().zip(background).all(|(&a, b)| a.abs_diff(b) <= 2), "a rounded corner: {corner:?}");
    // Until seat 1 uses its pointer, nobody else sees it: it visits seat
    // 0's workspace, and seat 0 finds no red arrow at the corner.
    let red_in = |pixels: &[u8], w: usize, xs: std::ops::Range<usize>, ys: std::ops::Range<usize>| {
        ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let p = &pixels[(y * w + x) * 4..(y * w + x) * 4 + 3];
                p[0] > 150 && p[1] < 130 && p[2] < 130
            })
            .count()
    };
    wm.msg("seat 1 workspace 1");
    let png = dir.join("idle-pointer.png");
    wm.msg(&format!("seat 0 screenshot {}", png.display()));
    let (w0, pixels) = read_png(&png);
    assert_eq!(red_in(&pixels, w0, 0..10, 0..10), 0, "seat 1's unused pointer isn't drawn for seat 0");
    wm.msg("seat 1 workspace 2");
    // Seat 1's pointer, over the gap left of its window (no app there):
    // the theme's arrow, tinted seat 1's red, its tip at the pointer.
    wm.msg("seat 1 pointer 4 300");
    let png = dir.join("cursor.png");
    wm.msg(&format!("seat 1 screenshot {}", png.display()));
    let (w1, pixels) = read_png(&png);
    let red = red_in(&pixels, w1, 4..40, 300..340);
    assert!(red > 10, "seat 1's cursor is drawn in its color: {red} red pixels");
    // Compared with grim's next, so taken once seat 0's view is still.
    wait_for("seat 0's view to settle", || (seat(&wm.tree(), 0)["animating"] == false).then_some(()));
    wm.msg(&format!("seat 0 screenshot {}", dir.join("seat0.png").display()));
    assert_eq!(read_png(&dir.join("seat0.png")).0, w);
    assert!(wm.try_msg("seat 1 screenshot relative.png").unwrap()["ok"] == false, "wm wants an absolute path");

    grim_captures(&wm, &dir, &tree);

    // Seat 1 comes over to workspace 1 and scrolls its own view there.
    wm.msg("seat 1 workspace 1");
    wm.msg("seat 1 focus left");
    wm.msg("seat 1 focus left");
    let tree = wm.tree();
    assert_eq!(focus(&tree, 1), Some(ids[0]));
    assert_eq!(view(&tree, 1), 0.0);
    assert!(view(&tree, 0) > 0.0, "seat 0's view stays where it was");
    assert_eq!(seat(&tree, 1)["animating"], false, "seat 1 isn't on screen: no animation");

    // Seat 1 clicks the window it sees: its focus, its view unmoved, seat 0
    // untouched.
    let (cx, cy) = center(&tree, 1, &windows(&tree, 1)[0]);
    wm.msg(&format!("seat 1 click {cx} {cy}"));
    let after = wm.tree();
    assert_eq!(focus(&after, 1), Some(ids[0]));
    assert_eq!(view(&after, 1), 0.0);
    assert_eq!(focus(&after, 0), Some(ids[2]));
    assert_eq!(seat(&after, 1)["pointer"]["x"].as_f64().unwrap() as i64, cx);

    // Seat 1's view scrolls a screen over, under its still pointer; a click
    // there goes to the window now under it, the one it focuses.
    wm.msg("seat 1 focus right");
    assert!(view(&wm.tree(), 1) > 0.0);
    wm.msg("seat 1 click");
    let tree = wm.tree();
    assert_eq!(focus(&tree, 1), Some(ids[1]));
    assert_eq!(seat(&tree, 1)["pointer"]["over"].as_u64(), Some(ids[1]), "the click went where the focus did");

    // Seat 0's animations: off moves at once, on animates and then settles.
    wm.msg("seat 0 animations off");
    wm.msg("seat 0 focus left");
    wm.msg("seat 0 focus left");
    let tree = wm.tree();
    assert_eq!(seat(&tree, 0)["animate"], false);
    assert_eq!(view(&tree, 0), 0.0);
    assert_eq!(seat(&tree, 0)["animating"], false);
    wm.msg("seat 0 animations on");
    wm.msg("seat 0 focus right");
    wm.msg("seat 0 focus right");
    assert_eq!(seat(&wm.tree(), 0)["animating"], true);
    wait_for("the animation to end", || (seat(&wm.tree(), 0)["animating"] == false).then_some(()));

    shot("screen.png");

    // Workspaces: seat 0 sends its window away; both seats on it move on.
    wm.msg("seat 0 focus left");
    wm.msg("seat 1 focus right");
    let tree = wm.tree();
    assert_eq!((focus(&tree, 0), focus(&tree, 1)), (Some(ids[1]), Some(ids[2])));
    wm.msg("seat 0 move-to-workspace 3");
    let tree = wm.tree();
    assert_eq!(windows(&tree, 1).len(), 2);
    assert_eq!(id_at(&tree, 3, 0), ids[1]);
    assert_eq!(focus(&tree, 0), Some(ids[2]), "focus moves on to the neighbor");
    assert_eq!(windows(&tree, 3)[0]["activated"], false, "nobody focuses it there");
    assert_eq!(windows(&tree, 1)[1]["activated"], true);
    assert_eq!(tree["screens"][0]["workspaces"].as_array().unwrap().len(), 3, "made on demand");
    if on_path("grim") {
        let moved = grim(&wm, &dir, &["-T", &ids[1].to_string()], "grim-moved.ppm");
        assert!(moved.is_some(), "a window moved to another workspace can still be captured");
    }
    // A subscriber hears the state, then each change as it happens.
    let stream = UnixStream::connect(&wm.sock).unwrap();
    stream.set_read_timeout(Some(TIMEOUT)).unwrap();
    writeln!(&stream, "subscribe").unwrap();
    let mut events = BufReader::new(stream);
    assert_eq!(next_event(&mut events, |_| true)["ok"], true);
    let seat0 = next_event(&mut events, |e| e["event"] == "seat" && e["id"] == 0);
    assert_eq!((seat0["change"].as_str(), seat0["number"].as_u64()), (Some("new"), Some(1)));
    let is_seat0 = |e: &Value| e["event"] == "seat" && e["id"] == 0;

    wm.msg("seat 0 workspace 3");
    let event = next_event(&mut events, is_seat0);
    assert_eq!((event["change"].as_str(), event["number"].as_u64()), (Some("change"), Some(3)));
    assert_eq!(event["focus"], ids[1]);
    let tree = wm.tree();
    assert_eq!(number(&tree, 0), 3);
    assert_eq!(focus(&tree, 0), Some(ids[1]));
    // Back, it has the window it left there, not the workspace's first.
    wm.msg("seat 0 workspace 1");
    assert_eq!(focus(&wm.tree(), 0), Some(ids[2]));

    // Closing seat 1's window hands seat 1 a neighbor.
    wm.msg("seat 1 close");
    let tree = wait_for("the window to close", || {
        let tree = wm.tree();
        (windows(&tree, 1).len() == 1).then_some(tree)
    });
    assert_eq!(id_at(&tree, 1, 0), ids[0]);
    assert_eq!(focus(&tree, 1), Some(ids[0]));
    next_event(&mut events, |e| e["event"] == "window" && e["change"] == "gone" && e["id"] == ids[2]);
    drop(events);

    // What wm started and has exited is reaped.
    wm.msg("spawn true");
    wait_for("exited children reaped", || (zombies(wm_pid) == 0).then_some(()));

    // Screens: a second (virtual) screen, then unplug the first. Seat 0 was
    // looking at it, so it moves to the one left; seat 1 stays on its
    // workspace, now floating, windows and all.
    let reply = wm.msg("screen-new");
    assert_eq!(reply["result"], 2);
    let tree = wm.tree();
    let second = &tree["screens"][1];
    assert_eq!((second["connected"].as_bool(), second["position"].as_u64()), (Some(true), Some(1)));
    let first_ws = seat(&tree, 0)["workspace"].as_u64().unwrap();
    assert_eq!(seat(&tree, 1)["workspace"].as_u64(), Some(first_ws), "seat 1 is on workspace 1 too");
    assert_eq!(second["seat"], Value::Null, "every seat is seen already");

    // Screen 1's columns past its right edge don't land on screen 2, whose
    // rectangle is next to it: each screen draws only its own.
    let more = [open_window(&wm, 0), open_window(&wm, 0), open_window(&wm, 0)];
    wm.msg("seat 0 animations off");
    for _ in 0..3 {
        wm.msg("seat 0 focus left");
    }
    let tree = wait_for("screen 1 to show the first column", || {
        let tree = wm.tree();
        (view(&tree, 0) == 0.0 && on_screen(&tree, 0).contains(&ids[0])).then_some(tree)
    });
    assert_eq!(windows(&tree, 1).len(), 4);
    let last = &windows(&tree, 1)[3];
    assert!(last["x"].as_i64().unwrap() > out_w, "the last column is past the edge: {last}");
    assert!(!on_screen(&tree, 0).contains(&more[2]));
    assert!(on_screen(&tree, 1).is_empty(), "nothing of screen 1's on screen 2: {:?}", on_screen(&tree, 1));
    wm.msg("seat 0 animations on");

    wm.msg("screen-remove 1");
    let tree = wm.tree();
    assert_eq!(tree["screens"][0]["connected"], false);
    assert_eq!(tree["screens"][1]["position"], 0, "screen 2 is the only one, leftmost");
    let floating = tree["workspaces"].as_array().unwrap().iter().find(|w| w["id"] == first_ws).unwrap().clone();
    assert_eq!(floating["floating"], true);
    assert_eq!(floating["windows"].as_array().unwrap().len(), 4, "its windows are still there");
    assert_eq!(seat(&tree, 0)["workspace"], tree["screens"][1]["active"], "seat 0 moved to screen 2");
    assert_eq!(seat(&tree, 1)["workspace"].as_u64(), Some(first_ws), "seat 1 stays, unseen");
    assert_eq!(seat(&tree, 1)["shown"], false);

    // Seat 0 brings the floating workspace over and goes there.
    wm.msg(&format!("seat 0 take-workspace {first_ws}"));
    let tree = wm.tree();
    assert_eq!(seat(&tree, 0)["workspace"].as_u64(), Some(first_ws));
    assert_eq!(tree["screens"][1]["active"].as_u64(), Some(first_ws), "screen 2 shows it");
    assert!(tree["screens"][0]["workspaces"].as_array().unwrap().iter().all(|w| w.as_u64() != Some(first_ws)));
    assert_eq!(seat(&tree, 0)["shown"], true);
    assert_eq!(focus(&tree, 0), Some(ids[0]), "the window there, focused");

    // Plugged back, screen 1 returns, with the workspaces it kept.
    wm.msg("screen-add 1");
    let tree = wm.tree();
    assert_eq!(tree["screens"][0]["connected"], true);
    assert_eq!(tree["screens"][0]["position"], 1, "back on the right");
    assert!(!tree["screens"][0]["workspaces"].as_array().unwrap().is_empty());
    assert_eq!(tree["screens"][0]["seat"], Value::Null, "no seat is on its workspaces");
    assert_eq!(tree["screens"][1]["seat"], 0, "seat 0 still looks at screen 2");
    assert!(wm.try_msg("screen-remove 9").unwrap()["ok"] == false);

    // Seat 1, unseen on a workspace of its own, gets the next new screen,
    // workspace and all.
    wm.msg("seat 1 workspace 1");
    let own = seat(&wm.tree(), 1)["workspace"].as_u64().unwrap();
    assert_ne!(Some(own), seat(&wm.tree(), 0)["workspace"].as_u64());
    assert_eq!(wm.msg("screen-new")["result"], 3);
    let tree = wm.tree();
    assert_eq!(tree["screens"][2]["seat"], 1);
    assert_eq!(tree["screens"][2]["workspaces"], serde_json::json!([own]));
    assert_eq!((seat(&tree, 0)["shown"].as_bool(), seat(&tree, 1)["shown"].as_bool()), (Some(true), Some(true)));

    // Seat 0 jumps to its workspace's first and last windows, then takes
    // the last one to workspace 4 and goes with it, still focused on it.
    let own_windows = |tree: &Value| -> Vec<u64> {
        let ws = seat(tree, 0)["workspace"].clone();
        let ws = tree["workspaces"].as_array().unwrap().iter().find(|w| w["id"] == ws).unwrap();
        ws["windows"].as_array().unwrap().iter().map(|w| w["id"].as_u64().unwrap()).collect()
    };
    let list = own_windows(&wm.tree());
    assert!(list.len() >= 2, "seat 0 has windows: {list:?}");
    wm.msg("seat 0 focus first");
    assert_eq!(focus(&wm.tree(), 0), Some(list[0]));
    wm.msg("seat 0 focus last");
    let last = *list.last().unwrap();
    assert_eq!(focus(&wm.tree(), 0), Some(last));
    wm.msg("seat 0 move-to-workspace 4 follow");
    let tree = wm.tree();
    assert_eq!(seat(&tree, 0)["number"], 4);
    assert_eq!(focus(&tree, 0), Some(last));
    assert_eq!(own_windows(&tree), vec![last]);

    dialog_floats(&wm, &dir);
    menu_grabs(&wm, &dir, 0);
    menu_grabs(&wm, &dir, 1);
    x11_apps(&wm, &dir);
    chromium_scale(&wm, &dir);
    clipboards(&wm);
    idle_per_seat(&wm, &dir);
    idle_inhibit(&wm, &dir);
    activation(&wm, &dir);
    focus_previous(&wm);
    tiled_fill(&wm);
    remote_input(&wm, &dir);
    pause_seat(&wm);
    seat_visibility(&wm, &dir);
    carried_input(&wm, &dir);
    session_lock(&wm, &dir);

    // Errors come back as errors.
    let reply = wm.try_msg("seat 7 focus left").unwrap();
    assert_eq!(reply["ok"], false);
    assert_eq!(wm.try_msg("fly").unwrap()["ok"], false);

    // The `wm msg` client.
    let out = Command::new(env!("CARGO_BIN_EXE_wm")).args(["msg", "tree"]).env("WM_SOCK", &wm.sock).output().unwrap();
    assert!(out.status.success());
    let reply: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(reply["result"]["screens"][1]["seat"], 0);
    let out = Command::new(env!("CARGO_BIN_EXE_wm")).args(["msg", "fly"]).env("WM_SOCK", &wm.sock).output().unwrap();
    assert_eq!(out.status.code(), Some(1));

    // Quit.
    wm.msg("quit");
    let exited = wait_for("wm to quit", || wm_process.0.try_wait().unwrap());
    assert!(exited.success(), "wm exited with {exited}");
    assert!(!wm.sock.exists(), "the control socket is removed");
    assert!(outer.exists(), "the outer socket stays");

    // Chromium draws with the GPU (Mesa EGL), so its buffers came as dmabufs.
    let log = fs::read_to_string(dir.join("wm.log")).unwrap();
    assert!(log.contains("dmabuf import accepted"), "Chromium's dmabufs were imported");
    assert!(!log.contains("dmabuf import rejected"), "no dmabuf was rejected");

    session_restore(&dir, &runtime, &host_display);
}

/// Start wm (two seats, no config file) with `args`, logging to `dir/<name>.log`.
fn start_wm(dir: &Path, runtime: &Path, host_display: &str, name: &str, args: &[&str]) -> (Group, Wm) {
    let config = dir.join("config.json");
    let log = fs::File::create(dir.join(format!("{name}.log"))).unwrap();
    let process = Command::new(env!("CARGO_BIN_EXE_wm"))
        .args(["--backend", "winit", "--seats", "2", "--config"])
        .arg(&config)
        .args(args)
        .env("XDG_RUNTIME_DIR", runtime)
        .env("WAYLAND_DISPLAY", host_display)
        .env_remove("WM_SOCK")
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .process_group(0)
        .spawn()
        .expect("start wm");
    let sock = wait_for("wm's control socket", || {
        fs::read_dir(runtime).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).find(|p| {
            let name = p.file_name().unwrap().to_string_lossy();
            name.starts_with("wm.") && name.ends_with(".sock")
        })
    });
    let wm = Wm { sock, runtime: runtime.to_path_buf() };
    wait_for("wm to answer", || wm.try_msg("tree"));
    (Group(process), wm)
}

/// No command switches a seat off, whoever sends it: only a hand's click on
/// the bar does (not testable nested, where nothing clicks; the VM checks
/// it). `busy` counts as the seat's work.
fn pause_seat(wm: &Wm) {
    let commands = |tree: &Value| seat(tree, 1)["commands"].as_u64().unwrap();
    for line in ["seat 0 pause 1 on", "pause 1", "seat 1 pause 1 on", "seat 1 pause 0 on"] {
        let reply = wm.try_msg(line).unwrap();
        assert_eq!(reply["ok"], false, "{line}: {reply}");
        assert!(reply["error"].as_str().unwrap().contains("click on the bar"), "{line}: {reply}");
    }
    let tree = wm.tree();
    assert_eq!((seat(&tree, 0)["paused"].as_bool(), seat(&tree, 1)["paused"].as_bool()), (Some(false), Some(false)));
    let before = commands(&tree);
    wm.msg("seat 1 busy");
    assert_eq!(commands(&wm.tree()), before + 1);
}

/// With `--session`, wm keeps the apps with windows in a file; restarted
/// with `--restore`, it starts them again, each window back on its seat's
/// workspace, in its column, full screen if it was, in its directory.
fn session_restore(dir: &Path, runtime: &Path, host_display: &str) {
    let file = dir.join("session.json");
    let _ = fs::remove_file(&file);
    let session = ["--session", file.to_str().unwrap()];
    let (mut process, wm) = start_wm(dir, runtime, host_display, "wm-session", &session);
    let home = dir.join("home");
    fs::create_dir_all(&home).unwrap();
    launch(&wm, 0, &format!("cd {}; exec {FOOT}", home.display()));
    launch(&wm, 0, &format!("{FOOT} --title second"));
    wm.msg("seat 0 workspace 3");
    launch(&wm, 0, FOOT);
    wm.msg("seat 0 fullscreen on");
    launch(&wm, 1, FOOT);
    let saved = wait_for("four apps in the session file", || {
        let entries = wm::session::parse(&fs::read_to_string(&file).ok()?);
        (entries.len() == 4).then_some(entries)
    });
    let places: Vec<_> = saved.iter().map(|e| (e.seat, e.place.number, e.place.column, e.place.fullscreen)).collect();
    assert_eq!(places, [(0, 1, 0, false), (0, 1, 1, false), (1, 2, 0, false), (0, 3, 0, true)]);
    assert_eq!(saved[0].app.cwd, home);
    assert!(saved[1].app.command.contains(&"second".to_string()), "{:?}", saved[1].app.command);

    wm.msg("restart");
    let exited = wait_for("wm to restart", || process.0.try_wait().unwrap());
    assert_eq!(exited.code(), Some(75));
    drop(process);
    let (_process, wm) = start_wm(dir, runtime, host_display, "wm-restore", &[&session[..], &["--restore"]].concat());
    let tree = wait_for("the apps back", || {
        let tree = wm.tree();
        let counts = [1, 2, 3].map(|n| windows(&tree, n).len());
        (counts == [2, 1, 1] && [1, 2, 3].iter().all(|&n| windows(&tree, n).iter().all(|w| w["configured"] == true)))
            .then_some(tree)
    });
    assert_eq!(windows(&tree, 3)[0]["fullscreen"], true);
    assert_eq!(number(&tree, 0), 1, "the user's seat is where it starts");
    // Saved again as it was: the same apps, places and directories.
    wait_for("the same session file", || (wm::session::parse(&fs::read_to_string(&file).ok()?) == saved).then_some(()));
}

/// Run `command` as seat `s`, its pid written to `dir/<name>.pid`.
fn spawn_tracked(wm: &Wm, s: usize, dir: &Path, name: &str, command: &str) -> PathBuf {
    let pid = dir.join(format!("{name}.pid"));
    let _ = fs::remove_file(&pid);
    wm.msg(&format!("seat {s} spawn echo $$ > {}; exec {command}", pid.display()));
    pid
}

fn kill(pid: &Path) {
    let pid = wait_for("a pid file", || fs::read_to_string(pid).ok().filter(|p| !p.trim().is_empty()));
    let _ = Command::new("kill").arg(pid.trim()).status();
}

/// A Quickshell bar keeps its room from the windows, and fuzzel takes the
/// keyboard of the seat that launched it, giving it back when it goes.
fn layer_shell(wm: &Wm, dir: &Path, focused: u64, shot: &dyn Fn(&str)) {
    if !on_path("quickshell") {
        eprintln!("layer shell: skipped, needs quickshell");
        return;
    }
    let qml = dir.join("bar.qml");
    fs::write(
        &qml,
        r#"import Quickshell
import Quickshell.Wayland
import QtQuick
ShellRoot {
    PanelWindow {
        anchors { top: true; left: true; right: true }
        implicitHeight: 30
        color: "steelblue"
        WlrLayershell.namespace: "e2e-bar"
    }
}
"#,
    )
    .unwrap();
    let full = wm.tree()["screens"][0]["area"].clone();
    let bar = spawn_tracked(wm, 0, dir, "bar", &format!("quickshell -p {}", qml.display()));
    // Its room is kept once it asks; its size shows with its first frame.
    let tree = wait_for("the bar, drawn, and its room", || {
        let tree = wm.tree();
        let screen = &tree["screens"][0];
        (screen["area"]["y"] == 30 && screen["layers"][0]["height"] == 30).then_some(tree)
    });
    let screen = &tree["screens"][0];
    assert_eq!(screen["layers"][0]["namespace"], "e2e-bar");
    assert_eq!(screen["layers"][0]["layer"], "top");
    assert_eq!(screen["layers"][0]["height"], 30);
    assert_eq!(screen["area"]["height"], full["height"].as_i64().unwrap() - 30);
    for window in windows(&tree, 1) {
        assert!(window["y"].as_i64().unwrap() > 30, "below the bar: {window}");
    }
    // The bar wants no keyboard: a click on it leaves the focus be.
    wm.msg("seat 0 click 5 5");
    let tree = wm.tree();
    assert_eq!(focus(&tree, 0), Some(focused));
    assert_eq!(seat(&tree, 0)["layer_focus"], Value::Null);

    if on_path("fuzzel") {
        // dmenu mode with nothing to pick: a stray click can't start an app.
        let launcher = spawn_tracked(wm, 0, dir, "fuzzel", "fuzzel --dmenu < /dev/null");
        wait_for("fuzzel to take seat 0's keyboard", || {
            (seat(&wm.tree(), 0)["layer_focus"] == "launcher").then_some(())
        });
        assert_eq!(seat(&wm.tree(), 1)["layer_focus"], Value::Null, "not seat 1's");
        // A click on the window in view (near its top, clear of fuzzel in
        // the middle) lands on it and leaves fuzzel the keyboard. Columns
        // are the screen's width, so it is the focused one: clicking another
        // window is the focus-follows-mouse step's, with a dialog.
        let tree = wm.tree();
        let (cx, _) = center(&tree, 0, &windows(&tree, 1)[2]);
        let top = windows(&tree, 1)[2]["y"].as_i64().unwrap() + 20;
        wm.msg(&format!("seat 0 click {cx} {top}"));
        let tree = wm.tree();
        assert_eq!(seat(&tree, 0)["pointer"]["over"], windows(&tree, 1)[2]["id"], "the click was on the window");
        assert_eq!(focus(&tree, 0), windows(&tree, 1)[2]["id"].as_u64(), "and it has the focus");
        assert_eq!(seat(&tree, 0)["layer_focus"], "launcher");
        shot("layers.png");
        kill(&launcher);
        wait_for("the keyboard back on the window", || {
            (seat(&wm.tree(), 0)["layer_focus"] == Value::Null).then_some(())
        });
        assert_eq!(focus(&wm.tree(), 0), Some(focused));
    } else {
        eprintln!("layer shell: fuzzel skipped, not on PATH");
    }

    // Full screen: the focused window covers the screen, bar and all; the
    // bar is neither drawn nor clicked; back, it is below the bar again.
    wm.msg("seat 0 fullscreen");
    // The tree has the window at the size it committed, centered in its
    // room until then: wait for the screen's.
    let tree = wait_for("the window to take the screen's size", || {
        let tree = wm.tree();
        let window = windows(&tree, 1).into_iter().find(|w| w["id"] == focused).unwrap();
        let screen = &tree["screens"][0];
        let full = (&window["width"], &window["height"]) == (&screen["width"], &screen["height"]);
        full.then_some(tree)
    });
    let window = windows(&tree, 1).into_iter().find(|w| w["id"] == focused).unwrap();
    assert_eq!(window["fullscreen"], true);
    assert_eq!(window["y"], 0);
    assert_eq!(window["x"].as_f64().unwrap() - view(&tree, 0), 0.0, "seat 0's view has it at the edge");
    let png = dir.join("fullscreen.png");
    wait_for("the bar hidden under the window", || {
        wm.msg(&format!("seat 0 screenshot {}", png.display()));
        let (w, pixels) = read_png(&png);
        let at = |x: usize, y: usize| pixels[(y * w + x) * 4..(y * w + x) * 4 + 3].to_vec();
        // Steel blue is the bar; the window's own is anything else.
        (at(w / 2, 10) != [70, 130, 180]).then_some(())
    });
    wm.msg("seat 0 click 300 10");
    assert_eq!(seat(&wm.tree(), 0)["pointer"]["over"], focused, "the click lands on the window, not the bar");
    wm.msg("seat 0 fullscreen off");
    let tree = wm.tree();
    let window = windows(&tree, 1).into_iter().find(|w| w["id"] == focused).unwrap();
    assert_eq!(window["fullscreen"], false);
    assert!(window["y"].as_i64().unwrap() > 30, "below the bar again: {window}");

    // A click-through bar on the right (Misu's rail leaves its edge so): the
    // next column starts at the area's edge, under it. Its border must not
    // show in the gap, nor the column take the pointer past the area.
    let side = dir.join("side.qml");
    fs::write(
        &side,
        r#"import Quickshell
import QtQuick
ShellRoot {
    PanelWindow {
        anchors { top: true; bottom: true; right: true }
        implicitWidth: 30
        color: "transparent"
        mask: Region {}
    }
}
"#,
    )
    .unwrap();
    let focused_x = |tree: &Value| {
        let window = windows(tree, 1).into_iter().find(|w| w["id"] == focused).unwrap();
        window["x"].as_f64().unwrap() - view(tree, 0)
    };
    let original_x = focused_x(&wm.tree());
    let side_bar = spawn_tracked(wm, 0, dir, "side-bar", &format!("quickshell -p {}", side.display()));
    let tree = wait_for("the side bar's room", || {
        let tree = wm.tree();
        (tree["screens"][0]["area"]["width"].as_i64()? == full["width"].as_i64()? - 30).then_some(tree)
    });
    let area = &tree["screens"][0]["area"];
    let right = area["x"].as_i64().unwrap() + area["width"].as_i64().unwrap();
    assert_eq!(focused_x(&tree), original_x, "adding the rail keeps the focused column aligned");
    assert_eq!(seat(&tree, 0)["animating"], false, "the narrower columns and view take effect together");
    wm.msg("seat 0 focus left");
    let next = windows(&wm.tree(), 1).into_iter().find(|w| w["id"] == focused).unwrap();
    wait_for("the next column at the area's edge", || {
        let tree = wm.tree();
        let next = windows(&tree, 1).into_iter().find(|w| w["id"] == focused)?;
        ((next["x"].as_f64()? - view(&tree, 0)).round() as i64 == right).then_some(())
    });
    wait_for("seat 0's view to settle", || (seat(&wm.tree(), 0)["animating"] == false).then_some(()));
    wm.msg(&format!("seat 0 pointer {} 300", right + 15));
    assert_ne!(seat(&wm.tree(), 0)["pointer"]["over"], next["id"], "past the area, the next column takes no pointer");
    let png = dir.join("neighbor.png");
    wm.msg(&format!("seat 0 screenshot {}", png.display()));
    let (w, pixels) = read_png(&png);
    let at = |x: i64| pixels[(300 * w + x as usize) * 4..(300 * w + x as usize) * 4 + 3].to_vec();
    assert_eq!(at(right - 1), at(right - 6), "no border of the next column in the gap");
    wm.msg("seat 0 focus right");
    wait_for("the focused column to settle", || (seat(&wm.tree(), 0)["animating"] == false).then_some(()));
    let margin_pixels = || {
        let png = dir.join("rail-removal.png");
        wm.msg(&format!("seat 0 screenshot {}", png.display()));
        let (w, pixels) = read_png(&png);
        let start = 300 * w * 4;
        pixels[start..start + 8 * 4].to_vec()
    };
    let margin = margin_pixels();
    kill(&side_bar);
    let tree = wait_for("the side bar's room back", || {
        let tree = wm.tree();
        (tree["screens"][0]["area"]["width"] == full["width"]).then_some(tree)
    });
    assert_eq!(focus(&tree, 0), Some(focused));
    assert_eq!(focused_x(&tree), original_x, "removing the rail keeps the focused column aligned");
    assert_eq!(seat(&tree, 0)["animating"], false, "the wider columns and view take effect together");
    for _ in 0..4 {
        assert_eq!(margin_pixels(), margin, "the previous column stays out of the left margin");
        sleep(Duration::from_millis(16));
    }

    kill(&bar);
    wait_for("the bar's room back", || (wm.tree()["screens"][0]["area"] == full).then_some(()));
}

/// Other programs capture through ext-image-copy-capture: grim takes the
/// screen as seat 0's screenshot shows it, and seat 1's window, though no
/// screen shows it, by its id in the tree.
fn grim_captures(wm: &Wm, dir: &Path, tree: &Value) {
    if !on_path("grim") {
        eprintln!("grim captures skipped: needs grim");
        return;
    }
    let grim = |args: &[&str], name: &str| grim(wm, dir, args, name).unwrap_or_else(|| panic!("grim {args:?}"));
    let pixel = |w: usize, rgb: &[u8], x: usize, y: usize| rgb[(y * w + x) * 3..(y * w + x) * 3 + 3].to_vec();
    let near = |a: &[u8], b: &[u8]| a.iter().zip(b).all(|(&a, &b)| a.abs_diff(b) <= 2);

    // The screen: seat 0's view, as its screenshot has it.
    let screen = &tree["screens"][0];
    let (w, h, rgb) = grim(&["-o", screen["name"].as_str().unwrap()], "grim-screen.ppm");
    assert_eq!((w as i64, h as i64), (screen["width"].as_i64().unwrap(), screen["height"].as_i64().unwrap()));
    // All but seat 0's pointer (grim leaves it out) and a blinking cursor.
    let (_, rgba) = read_png(&dir.join("seat0.png"));
    let differ =
        rgb.as_chunks::<3>().0.iter().zip(rgba.as_chunks::<4>().0).filter(|(a, b)| !near(&a[..], &b[..3])).count();
    assert!(differ < w * h / 100, "grim and wm's screenshot agree: {differ} pixels differ");

    // Seat 1's window, off screen, alone at its own size.
    let theirs = &windows(tree, 2)[0];
    let id = theirs["id"].as_u64().unwrap().to_string();
    let (w, h, rgb) = grim(&["-T", &id], "grim-window.ppm");
    assert_eq!((w as i64, h as i64), (theirs["width"].as_i64().unwrap(), theirs["height"].as_i64().unwrap()));
    assert!(!near(&pixel(w, &rgb, w / 2, h / 2), &[20, 20, 25]), "the window, not the background");
}

/// Capture with grim on wm's display: width, height, RGB rows; None if it
/// failed.
fn grim(wm: &Wm, dir: &Path, args: &[&str], name: &str) -> Option<(usize, usize, Vec<u8>)> {
    let path = dir.join(name);
    let status = wm.client("grim").args(["-t", "ppm"]).args(args).arg(&path).status().unwrap();
    status.success().then(|| read_ppm(&path))
}

/// A binary PPM (grim -t ppm): width, height, RGB rows.
fn read_ppm(path: &Path) -> (usize, usize, Vec<u8>) {
    let data = fs::read(path).unwrap();
    let mut fields = Vec::new();
    let mut i = 0;
    while fields.len() < 4 {
        while data[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        while !data[i].is_ascii_whitespace() {
            i += 1;
        }
        fields.push(String::from_utf8_lossy(&data[start..i]).to_string());
    }
    assert_eq!(fields[0], "P6");
    let (w, h): (usize, usize) = (fields[1].parse().unwrap(), fields[2].parse().unwrap());
    (w, h, data[i + 1..].to_vec())
}

/// A PNG's width and RGBA pixels.
fn read_png(path: &Path) -> (usize, Vec<u8>) {
    let decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(path).unwrap()));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    (info.width as usize, pixels)
}

/// A GTK window opens a dialog for itself: the dialog floats over it, centered,
/// at its own size, focused; the window has a full-screen column.
fn dialog_floats(wm: &Wm, dir: &Path) {
    if !has_gtk4() {
        eprintln!("dialogs: skipped, needs python3 with GTK 4");
        return;
    }
    let pid = spawn_dialog(wm, dir, "wayland", "e2e-parent", "e2e-dialog");
    let (parent, dialog) = wait_for("the window and its dialog", || {
        let tree = wm.tree();
        let (parent, dialog) = (titled(&tree, "e2e-parent")?, titled(&tree, "e2e-dialog")?);
        (dialog["configured"] == true && dialog["width"].as_i64()? > 0).then_some((parent, dialog))
    });
    let n = |w: &Value, k: &str| w[k].as_i64().unwrap();
    assert_eq!((parent["floating"].as_bool(), dialog["floating"].as_bool()), (Some(false), Some(true)));
    assert_eq!(parent["workspace"], dialog["workspace"]);
    assert!(n(&dialog, "width") < n(&parent, "width"), "its own size, not a column's: {dialog}");
    for (x, w) in [("x", "width"), ("y", "height")] {
        let (parent_mid, dialog_mid) = (n(&parent, x) + n(&parent, w) / 2, n(&dialog, x) + n(&dialog, w) / 2);
        assert!((parent_mid - dialog_mid).abs() <= 1, "centered over its parent along {x}: {parent} {dialog}");
    }
    assert_eq!(focus(&wm.tree(), 0), dialog["id"].as_u64(), "the dialog has the focus");
    wm.msg(&format!("seat 0 screenshot {}", dir.join("dialog.png").display()));

    // Focus follows the mouse, once the config says so (and `reload`):
    // onto the window beside the dialog, then back onto the dialog.
    let config = dir.join("config.json");
    fs::write(&config, r#"{"input": {"focus_follows_mouse": true}}"#).unwrap();
    wm.msg("seat 0 reload");
    let tree = wm.tree();
    let (px, py) = center(&tree, 0, &parent);
    wm.msg(&format!("seat 0 pointer {} {}", px - n(&parent, "width") / 2 + 30, py));
    assert_eq!(focus(&wm.tree(), 0), parent["id"].as_u64(), "the window under the pointer");
    let (dx, dy) = center(&tree, 0, &dialog);
    wm.msg(&format!("seat 0 pointer {dx} {dy}"));
    assert_eq!(focus(&wm.tree(), 0), dialog["id"].as_u64(), "back on the dialog");
    fs::write(&config, "{}").unwrap();
    wm.msg("seat 0 reload");
    kill(&pid);
    wait_for("the window and dialog to go", || {
        let tree = wm.tree();
        (titled(&tree, "e2e-parent").is_none() && titled(&tree, "e2e-dialog").is_none()).then_some(())
    });
}

/// Run, as seat 0, a GTK window titled `parent` on GDK `backend` that opens
/// a dialog titled `dialog` for itself; its pid file.
fn spawn_dialog(wm: &Wm, dir: &Path, backend: &str, parent: &str, dialog: &str) -> PathBuf {
    let script = dir.join(format!("{parent}.py"));
    fs::write(
        &script,
        format!(
            r#"import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
Gtk.init()
parent = Gtk.Window(title={parent:?})
parent.present()
def dialog():
    Gtk.Window(title={dialog:?}, transient_for=parent, default_width=320, default_height=180).present()
    return False
GLib.timeout_add(500, dialog)
GLib.MainLoop().run()
"#
        ),
    )
    .unwrap();
    spawn_tracked(wm, 0, dir, parent, &format!("env GDK_BACKEND={backend} python3 {}", script.display()))
}

/// A GTK window's menu (an autohide popover, an xdg_popup grab) holds the
/// pointer and keyboard of seat `s`, which started the app and works in it,
/// and no one else's; a click of its own outside it closes it. GTK names
/// seat 0 for the grab either way.
fn menu_grabs(wm: &Wm, dir: &Path, s: usize) {
    if !has_gtk4() {
        eprintln!("menus: skipped, needs python3 with GTK 4");
        return;
    }
    let closed = dir.join(format!("menu-closed-{s}"));
    let script = dir.join(format!("menu-{s}.py"));
    fs::write(
        &script,
        format!(
            r#"import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
Gtk.init()
window = Gtk.Window(title="e2e-menu-{s}")
box = Gtk.Box(valign=Gtk.Align.START, halign=Gtk.Align.START)
button = Gtk.Button(label="menu")
box.append(button)
window.set_child(box)
popover = Gtk.Popover(autohide=True, child=Gtk.Label(label="an item"))
popover.set_parent(button)
popover.connect("closed", lambda _: open({closed:?}, "w").write("closed"))
window.present()
GLib.timeout_add(1500, lambda: popover.popup() and False)
GLib.MainLoop().run()
"#,
            closed = closed.display().to_string()
        ),
    )
    .unwrap();
    let title = format!("e2e-menu-{s}");
    let pid = spawn_tracked(
        wm,
        s,
        dir,
        &format!("menu-{s}"),
        &format!("env GDK_BACKEND=wayland python3 {}", script.display()),
    );
    // Seat s works in the window (its pointer there) before the menu opens.
    let window = wait_for("the menu's window", || titled(&wm.tree(), &title));
    let (x, y) = center(&wm.tree(), s, &window);
    let low = y + window["height"].as_i64().unwrap() / 3;
    wm.msg(&format!("seat {s} pointer {x} {low}"));
    wait_for(&format!("the menu to grab seat {s}"), || (seat(&wm.tree(), s)["grab"] == true).then_some(()));
    let tree = wm.tree();
    assert_eq!(seat(&tree, 1 - s)["grab"], false, "seat {} is free", 1 - s);
    wm.msg(&format!("seat {s} screenshot {}", dir.join(format!("menu-{s}.png")).display()));
    assert!(!closed.exists());

    if s != 0 {
        // GTK closes it only on a click of the seat it named (seat 0): the
        // agent picks an item or presses Escape. Gone with its app.
        kill(&pid);
        wait_for(&format!("seat {s} free again"), || (seat(&wm.tree(), s)["grab"] == false).then_some(()));
        return;
    }
    // Seat 0 clicks low in the window, far from the menu by the button.
    wm.msg(&format!("seat {s} click {x} {low}"));
    wait_for(&format!("seat {s}'s menu closed"), || closed.exists().then_some(()));
    // Free again: its next frame lets go of the grab, the keyboard is back
    // on the window.
    wait_for(&format!("seat {s} free again"), || (seat(&wm.tree(), s)["grab"] == false).then_some(()));
    assert_eq!(focus(&wm.tree(), s), window["id"].as_u64());
    kill(&pid);
}

/// An X11 app (GTK on its X11 backend) through xwayland-satellite: its
/// window is an ordinary one in the layout, and its transient dialog floats
/// over it.
fn x11_apps(wm: &Wm, dir: &Path) {
    let tree = wm.tree();
    let Some(display) = tree["x_display"].as_str() else {
        // There but not serving: it died (wm.log has why).
        assert!(!on_path("xwayland-satellite"), "xwayland-satellite is on PATH but serves no display");
        eprintln!("X11 apps: skipped, needs xwayland-satellite");
        return;
    };
    assert!(display.starts_with(':'), "{display}");
    let pid = spawn_dialog(wm, dir, "x11", "e2e-x11", "e2e-x11-dialog");
    let (parent, dialog) = wait_for("the X11 window and its dialog", || {
        let tree = wm.tree();
        let (parent, dialog) = (titled(&tree, "e2e-x11")?, titled(&tree, "e2e-x11-dialog")?);
        (dialog["width"].as_i64()? > 0).then_some((parent, dialog))
    });
    assert_eq!(
        (parent["floating"].as_bool(), dialog["floating"].as_bool()),
        (Some(false), Some(true)),
        "{parent} {dialog}"
    );
    assert_eq!(parent["workspace"], dialog["workspace"]);
    assert_eq!(focus(&wm.tree(), 0), dialog["id"].as_u64(), "the dialog has seat 0's focus");
    // What seat 0 copies pastes into X11 apps: satellite takes the clipboard
    // from the last wl_seat it sees, which was seat 1's.
    if on_path("wl-copy") {
        let copied = wm.client("wl-copy").args(["--seat", "seat0", "e2e-clip"]).status().unwrap();
        assert!(copied.success());
        let read = r#"import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gdk, GLib
Gtk.init()
loop = GLib.MainLoop()
def done(clipboard, result):
    try: print(clipboard.read_text_finish(result) or "")
    except GLib.Error: print("")
    loop.quit()
Gdk.Display.get_default().get_clipboard().read_text_async(None, done)
loop.run()
"#;
        wait_for("seat 0's clipboard in an X11 app", || {
            let out = Command::new("python3")
                .args(["-c", read])
                .env("GDK_BACKEND", "x11")
                .env("DISPLAY", display)
                .output()
                .ok()?;
            (String::from_utf8_lossy(&out.stdout).trim() == "e2e-clip").then_some(())
        });
    } else {
        eprintln!("X11 clipboard: skipped, needs wl-copy");
    }
    wm.msg(&format!("seat 0 screenshot {}", dir.join("x11.png").display()));
    kill(&pid);
    wait_for("the X11 windows to go", || {
        let tree = wm.tree();
        (titled(&tree, "e2e-x11").is_none() && titled(&tree, "e2e-x11-dialog").is_none()).then_some(())
    });
}

/// Chromium with a forced scale below 1 (Misu's Brave at 0.9) fills its
/// window on Wayland: wp_fractional_scale tells it the surface is at 1×, so
/// it sizes its buffer to the window and lays out at 0.9 inside. Without it,
/// it drew a buffer 0.9 the window's size into its corner.
fn chromium_scale(wm: &Wm, dir: &Path) {
    let Some(browser) = ["chromium", "helium-browser", "brave-origin"].into_iter().find(|b| on_path(b)) else {
        eprintln!("Chromium scale: skipped, needs chromium, helium-browser or brave-origin");
        return;
    };
    // Brave Origin opens on its purchase screen in a new profile, not the
    // page; accepting the free tier first skips it (others ignore the key).
    let profile = dir.join("chromium");
    fs::create_dir_all(&profile).unwrap();
    fs::write(profile.join("Local State"), r#"{"brave":{"origin":{"free_tier_accepted":true}}}"#).unwrap();
    // Its own config dir: no flags file from the user's (Misu's Brave is on X11).
    let command = format!(
        "env XDG_CONFIG_HOME={0}/chromium-config {browser} --user-data-dir={0}/chromium --ozone-platform=wayland \
         --force-device-scale-factor=0.9 --no-first-run --no-default-browser-check \
         'data:text/html,<body style=\"background:magenta\">'",
        dir.display()
    );
    let pid = spawn_tracked(wm, 0, dir, "chromium", &command);
    let png = dir.join("chromium.png");
    let (window, corner) = wait_for("Chromium's magenta page out to its window's corner", || {
        let tree = wm.tree();
        let window = focused_window(&tree, 0)
            .filter(|w| w["app_id"].as_str().is_some_and(|a| a.contains(browser.split('-').next().unwrap())))?;
        wm.msg(&format!("seat 0 screenshot {}", png.display()));
        let (w, pixels) = read_png(&png);
        let (x, y) = (
            (window["x"].as_u64()? + window["width"].as_u64()? - 10) as usize,
            (window["y"].as_u64()? + window["height"].as_u64()? - 10) as usize,
        );
        let corner = pixels[(y * w + x) * 4..(y * w + x) * 4 + 3].to_vec();
        (corner[0] > 200 && corner[1] < 60 && corner[2] > 200).then_some((window, corner))
    });
    eprintln!("Chromium at 0.9 fills {}x{}: {corner:?} at its corner", window["width"], window["height"]);
    // At 0.9 it commits a window a pixel wider than its column (1256 here
    // rounds to 1257): cut to the column, none of its page shows past it,
    // where the next column's view would see it.
    let view = wait_for("seat 0's view to settle", || {
        let tree = wm.tree();
        (seat(&tree, 0)["animating"] == false).then(|| seat(&tree, 0)["view"].as_f64().unwrap())
    });
    wm.msg(&format!("seat 0 screenshot {}", png.display()));
    let (w, pixels) = read_png(&png);
    // Its right edge on screen; past it, its border (BORDER px), then the gap.
    let right = (window["x"].as_f64().unwrap() - view) as usize + window["width"].as_u64().unwrap() as usize;
    let y = window["y"].as_u64().unwrap() as usize + 100;
    let magenta = |x: usize| {
        let p = &pixels[(y * w + x) * 4..(y * w + x) * 4 + 3];
        p[0] > 200 && p[1] < 60 && p[2] > 200
    };
    assert!(magenta(right - 1), "Chromium's page reaches its column's edge");
    assert!(!(right..right + 4).any(magenta), "Chromium's page shows past its column");
    // Closed as a user would: Brave's launcher script runs it as a child, so
    // killing the script alone leaves the browser up.
    wm.msg("seat 0 close");
    kill(&pid);
    let id = window["id"].clone();
    wait_for("Chromium's window to go", || {
        let tree = wm.tree();
        (!tree["workspaces"].as_array()?.iter().flat_map(|w| w["windows"].as_array().unwrap()).any(|w| w["id"] == id))
            .then_some(())
    });
}

/// A locker locks every seat: the keyboard of the seat it is (seat 0, as
/// no seat launched it) goes to it, every seat's commands and
/// screenshots are refused, the screen shows only it. A second locker is
/// refused; the first dying leaves the session locked until another takes
/// over and unlocks.
fn session_lock(wm: &Wm, dir: &Path) {
    let (runtime, display) = (&wm.runtime, wm.display());
    let refused = |line: &str| {
        let reply = wm.try_msg(line).unwrap();
        reply["ok"] == false && reply["error"].as_str().is_some_and(|e| e.contains("locked"))
    };
    let focused = focus(&wm.tree(), 0);

    let mut first = locker::Locker::lock(runtime, &display, [200, 30, 30], dir);
    first.wait("the lock", |s| s.locked);
    assert_eq!(wm.tree()["locked"], true);
    first.wait("seat 0's keyboard on the lock surface", |s| s.drawn >= 1 && s.keyboards.len() == 1);
    assert!(refused("seat 1 focus left"), "commands are refused while locked");
    assert!(refused("seat 0 spawn true"));
    assert!(refused(&format!("screenshot {}", dir.join("locked.png").display())), "screenshots are refused");
    assert!(!dir.join("locked.png").exists());
    if on_path("grim") {
        let screen = wm.tree()["screens"][0]["name"].as_str().unwrap().to_string();
        let (w, h, rgb) = grim(wm, dir, &["-o", &screen], "grim-locked.ppm").expect("grim while locked");
        let red = rgb.as_chunks::<3>().0.iter().filter(|p| p[0] > 150 && p[1] < 80 && p[2] < 80).count();
        assert!(red > w * h * 9 / 10, "the screen shows only the locker: {red} of {} pixels red", w * h);
    }

    let mut second = locker::Locker::lock(runtime, &display, [30, 200, 30], dir);
    second.wait("the second locker's refusal", |s| s.finished);
    assert!(!second.seen().locked);
    drop(second);

    first.crash();
    sleep(Duration::from_millis(300));
    assert_eq!(wm.tree()["locked"], true, "a crashed locker leaves the session locked");
    assert!(refused("seat 0 focus left"));
    let mut third = locker::Locker::lock(runtime, &display, [30, 30, 200], dir);
    third.wait("a new locker taking over", |s| s.locked && s.keyboards.len() == 1);
    third.unlock();
    wait_for("the unlock", || (wm.tree()["locked"] == false).then_some(()));
    assert_eq!(focus(&wm.tree(), 0), focused, "focus is as it was");
    assert_eq!(wm.try_msg("seat 0 focus left").unwrap()["ok"], true);
}

/// Each seat has its own clipboard and primary selection, which wl-copy and
/// wl-paste reach through data control, with no window.
fn clipboards(wm: &Wm) {
    if !on_path("wl-copy") || !on_path("wl-paste") {
        eprintln!("clipboards skipped: needs wl-clipboard");
        return;
    }
    let tree = wm.tree();
    let name = |s: usize| seat(&tree, s)["name"].as_str().unwrap().to_string();
    // As seat 1's: a client no seat launched sees seat 0 alone.
    let run = |program: &str, args: &[&str]| {
        let out = wm
            .client(program)
            .env("WM_LAUNCH_SEAT", "1")
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let (seat0, seat1) = (name(0), name(1));
    assert!(run("wl-copy", &["--seat", &seat0, "copied by seat 0"]).0);
    assert!(run("wl-copy", &["--seat", &seat0, "--primary", "selected by seat 0"]).0);
    assert!(run("wl-copy", &["--seat", &seat1, "copied by seat 1"]).0);
    let paste = |seat: &str, primary: bool| {
        let mut args = vec!["--seat", seat, "--no-newline"];
        if primary {
            args.push("--primary");
        }
        wait_for("a paste", || {
            let (ok, text) = run("wl-paste", &args);
            (ok && !text.is_empty()).then_some(text)
        })
    };
    assert_eq!(paste(&seat0, false), "copied by seat 0");
    assert_eq!(paste(&seat0, true), "selected by seat 0");
    assert_eq!(paste(&seat1, false), "copied by seat 1", "seat 1's clipboard is its own");
    let (ok, text) = run("wl-paste", &["--seat", &seat1, "--primary", "--no-newline"]);
    assert!(!ok || text.is_empty(), "seat 1 selected nothing: {text:?}");
}

/// swayidle runs on wm, once per seat: seat 0 goes idle while seat 1 keeps
/// working, and comes back with its own input.
fn idle_per_seat(wm: &Wm, dir: &Path) {
    if !on_path("swayidle") {
        eprintln!("idle skipped: needs swayidle");
        return;
    }
    let tree = wm.tree();
    let file = |name: &str| dir.join(name);
    let swayidle = |s: usize| {
        let name = seat(&tree, s)["name"].as_str().unwrap().to_string();
        let (idle, back) = (file(&format!("idle{s}")), file(&format!("back{s}")));
        let child = wm
            .client("swayidle")
            .env("WM_LAUNCH_SEAT", s.to_string())
            .args(["-S", &name, "timeout", "1"])
            .arg(format!("touch {}", idle.display()))
            .arg("resume")
            .arg(format!("touch {}", back.display()))
            .stderr(fs::File::create(file(&format!("swayidle{s}.log"))).unwrap())
            .process_group(0)
            .spawn()
            .unwrap();
        Group(child)
    };
    let (mut idle0, _idle1) = (swayidle(0), swayidle(1));
    // Seat 1 keeps moving; seat 0 does nothing.
    let start = Instant::now();
    let mut x = 10.0;
    while start.elapsed() < Duration::from_millis(2500) {
        wm.msg(&format!("seat 1 pointer {x} 10"));
        x = if x == 10.0 { 20.0 } else { 10.0 };
        sleep(Duration::from_millis(200));
    }
    assert!(
        idle0.0.try_wait().unwrap().is_none(),
        "swayidle runs on wm: {}",
        fs::read_to_string(file("swayidle0.log")).unwrap()
    );
    assert!(file("idle0").exists(), "seat 0 went idle");
    assert!(!file("idle1").exists(), "seat 1 stayed active");
    wm.msg("seat 0 pointer 30 30");
    wait_for("seat 0 back from idle", || file("back0").exists().then_some(()));
}

/// Idle inhibit: an app on seat 0's workspace that keeps idle off holds
/// seat 0 awake while a screen shows it, and seat 1, elsewhere, still idles.
/// Hidden (seat 0 on another workspace), it holds nothing; shown again, seat
/// 0 is back from idle; once the app is gone, seat 0 idles again.
fn idle_inhibit(wm: &Wm, dir: &Path) {
    let exe = std::env::current_exe().unwrap();
    let app = exe.ancestors().map(|d| d.join("examples/one_seat")).find(|p| p.exists());
    let (Some(app), true) = (app, on_path("swayidle")) else {
        eprintln!("idle inhibit: skipped, needs swayidle and the one_seat example");
        return;
    };
    let tree = wm.tree();
    let home = number(&tree, 0);
    assert_ne!(seat(&tree, 1)["workspace"], seat(&tree, 0)["workspace"], "seat 1 works elsewhere");
    let pid = spawn_tracked(wm, 0, dir, "inhibit", &format!("{} /dev/null inhibit", app.display()));
    let id = wait_for("the inhibiting window", || {
        let tree = wm.tree();
        focused_window(&tree, 0)
            .filter(|w| w["app_id"] == "one-seat" && w["configured"] == true)
            .map(|w| w["id"].clone())
    });
    // Whether a screen draws the app.
    let shown = || {
        let tree = wm.tree();
        (0..tree["screens"].as_array().unwrap().len()).any(|i| on_screen(&tree, i).contains(&id.as_u64().unwrap()))
    };
    let file = |name: &str| dir.join(name);
    for name in ["inhibit-idle0", "inhibit-back0", "inhibit-idle1"] {
        let _ = fs::remove_file(file(name));
    }
    let swayidle = |s: usize| {
        let name = seat(&tree, s)["name"].as_str().unwrap().to_string();
        let child = wm
            .client("swayidle")
            .env("WM_LAUNCH_SEAT", s.to_string())
            .args(["-S", &name, "timeout", "1"])
            .arg(format!("touch {}", file(&format!("inhibit-idle{s}")).display()))
            .arg("resume")
            .arg(format!("touch {}", file(&format!("inhibit-back{s}")).display()))
            .process_group(0)
            .spawn()
            .unwrap();
        Group(child)
    };
    let (_idle0, _idle1) = (swayidle(0), swayidle(1));
    sleep(Duration::from_millis(2500));
    assert!(shown(), "the app is on seat 0's screen");
    assert!(!file("inhibit-idle0").exists(), "seat 0 stays awake while it sees the app");
    assert!(file("inhibit-idle1").exists(), "seat 1 idles: it doesn't see the app");

    // Hidden: seat 0 idles.
    wm.msg(&format!("seat 0 workspace {}", if home == 9 { 8 } else { 9 }));
    wait_for("no screen to show the app", || (!shown()).then_some(()));
    wait_for("seat 0 idle with the app hidden", || file("inhibit-idle0").exists().then_some(()));
    // Shown again: back from idle, with no input.
    wm.msg(&format!("seat 0 workspace {home}"));
    wait_for("seat 0 back with the app shown", || file("inhibit-back0").exists().then_some(()));
    let _ = fs::remove_file(file("inhibit-idle0"));
    sleep(Duration::from_millis(2000));
    assert!(!file("inhibit-idle0").exists(), "seat 0 stays awake again");

    // Gone: seat 0 idles again.
    kill(&pid);
    wait_for("the app gone", || (!shown()).then_some(()));
    wait_for("seat 0 idle with the app gone", || file("inhibit-idle0").exists().then_some(()));
}

/// xdg-activation: launching a single-instance GTK app again, from another
/// workspace, brings seat 0 back to its window (the second launch hands
/// the first wm's token); seat 1 doesn't move. The app presenting itself
/// with no fresh input moves nothing.
fn activation(wm: &Wm, dir: &Path) {
    if !has_gtk4() || std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("activation: skipped, needs python3 with GTK 4 and a session bus");
        return;
    }
    let script = dir.join("activate.py");
    let id = format!("org.wm.e2e.activate{}", std::process::id());
    fs::write(
        &script,
        format!(
            r#"import os, signal, gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
app = Gtk.Application(application_id={id:?})
def activate(app):
    if app.get_windows():
        app.get_windows()[0].present()
        return
    window = Gtk.ApplicationWindow(application=app, title="e2e-activate")
    window.present()
    open({pid:?}, "w").write(str(os.getpid()))
    GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR1, lambda: window.present() or True)
app.connect("activate", activate)
app.run([])
"#,
            pid = dir.join("activate.pid").display().to_string()
        ),
    )
    .unwrap();
    let run = format!("env GDK_BACKEND=wayland python3 {}", script.display());
    wm.msg(&format!("seat 0 spawn {run}"));
    let window = wait_for("the app's window", || titled(&wm.tree(), "e2e-activate"));
    let (id, home) = (window["id"].as_u64(), window["workspace"].clone());
    wait_for("seat 0 on it", || (focus(&wm.tree(), 0) == id).then_some(()));
    let theirs = |tree: &Value| (seat(tree, 1)["workspace"].clone(), focus(tree, 1));
    let before = theirs(&wm.tree());

    wm.msg("seat 0 workspace 6");
    assert_ne!(seat(&wm.tree(), 0)["workspace"], home);
    wm.msg(&format!("seat 0 spawn {run}"));
    wait_for("seat 0 brought back to the window", || {
        let tree = wm.tree();
        (seat(&tree, 0)["workspace"] == home && focus(&tree, 0) == id).then_some(())
    });
    assert_eq!(theirs(&wm.tree()), before, "seat 1 didn't move");

    wm.msg("seat 0 workspace 6");
    let away = seat(&wm.tree(), 0)["workspace"].clone();
    let pid = fs::read_to_string(dir.join("activate.pid")).unwrap();
    Command::new("kill").args(["-USR1", pid.trim()]).status().unwrap();
    sleep(Duration::from_millis(700));
    assert_eq!(seat(&wm.tree(), 0)["workspace"], away, "no input behind it: nothing moves");
    Command::new("kill").arg(pid.trim()).status().unwrap();
}

/// `focus previous` flips between a seat's last two windows, across
/// workspaces too; a closed window leaves the one before it to go back to.
fn focus_previous(wm: &Wm) {
    wm.msg("seat 0 workspace 1");
    wm.msg("seat 0 focus first");
    let first = focus(&wm.tree(), 0);
    wm.msg("seat 0 focus last");
    let last = focus(&wm.tree(), 0);
    assert_ne!(first, last, "seat 0 has two windows to flip between");
    wm.msg("seat 0 focus previous");
    assert_eq!(focus(&wm.tree(), 0), first);
    wm.msg("seat 0 focus previous");
    assert_eq!(focus(&wm.tree(), 0), last);

    // Over to another workspace's window, and back.
    let home = seat(&wm.tree(), 0)["workspace"].clone();
    wm.msg("seat 0 workspace 2");
    let there_ws = seat(&wm.tree(), 0)["workspace"].clone();
    wm.msg(&format!("seat 0 spawn {FOOT}"));
    let there = wait_for("a foot window there", || {
        let tree = wm.tree();
        let ws = tree["workspaces"].as_array().unwrap().iter().find(|w| w["id"] == there_ws)?.clone();
        let id = ws["windows"].as_array()?.first()?["id"].as_u64()?;
        (focus(&tree, 0) == Some(id)).then_some(id)
    });
    wm.msg("seat 0 focus previous");
    let tree = wm.tree();
    assert_eq!((seat(&tree, 0)["workspace"].clone(), focus(&tree, 0)), (home.clone(), last));
    wm.msg("seat 0 focus previous");
    let tree = wm.tree();
    assert_eq!((seat(&tree, 0)["workspace"].clone(), focus(&tree, 0)), (there_ws, Some(there)));

    // It closes: the window before it is the one to go back to.
    wm.msg("seat 0 close");
    wait_for("the window closed", || (focus(&wm.tree(), 0) != Some(there)).then_some(()));
    wm.msg("seat 0 focus previous");
    let tree = wm.tree();
    assert_eq!((seat(&tree, 0)["workspace"].clone(), focus(&tree, 0)), (home, last));
}

/// A column's window is tiled: foot as it comes (`resize-by-cells`, which
/// rounds a floating window down to whole character cells) fills its
/// column exactly, and keeps that size when its font grows (Ctrl+=).
fn tiled_fill(wm: &Wm) {
    let home = number(&wm.tree(), 0);
    wm.msg("seat 0 workspace 6");
    let ws = seat(&wm.tree(), 0)["workspace"].clone();
    wm.msg("seat 0 spawn foot --config /dev/null");
    // The window on seat 0's workspace and its column's size: its screen's
    // area less the gaps.
    let fill = |tree: &Value| -> Option<(Value, i64, i64)> {
        let window = tree["workspaces"].as_array()?.iter().find(|w| w["id"] == ws)?["windows"].get(0)?.clone();
        let screen = tree["screens"].as_array()?.iter().find(|s| s["id"] == seat(tree, 0)["screen"])?;
        let (w, h) = (screen["area"]["width"].as_i64()? - 2 * 12, screen["area"]["height"].as_i64()? - 2 * 12);
        Some((window, w, h))
    };
    let filled = |tree: &Value| fill(tree).is_some_and(|(win, w, h)| win["width"] == w && win["height"] == h);
    wait_for("foot to fill its column", || filled(&wm.tree()).then_some(()));
    wm.msg("seat 0 key ctrl+equal");
    sleep(Duration::from_millis(500));
    let tree = wm.tree();
    assert!(filled(&tree), "the same size with a bigger font: {:?}", fill(&tree));
    wm.msg("seat 0 close");
    wait_for("the foot closed", || fill(&wm.tree()).is_none().then_some(()));
    wm.msg(&format!("seat 0 workspace {home}"));
}

/// The seats an app sees: one seat 0 launched sees seat 0 alone; one seat 1
/// launched sees seat 1 and seat 0, so the user can work in it too; one no
/// seat launched (D-Bus started it) is seat 0's.
fn seat_visibility(wm: &Wm, dir: &Path) {
    if !has_gtk4() {
        eprintln!("seat visibility: skipped, needs python3 with GTK 4");
        return;
    }
    let script = dir.join("seats.py");
    fs::write(
        &script,
        r#"import sys, gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gdk
Gtk.init()
open(sys.argv[1], "w").write(str(len(Gdk.Display.get_default().list_seats())))
"#,
    )
    .unwrap();
    for (s, expected) in [(0, "1"), (1, "2")] {
        let out = dir.join(format!("seats-{s}"));
        let _ = fs::remove_file(&out);
        spawn_tracked(
            wm,
            s,
            dir,
            &format!("seats-{s}"),
            &format!("env GDK_BACKEND=wayland python3 {} {}", script.display(), out.display()),
        );
        let seen = wait_for(&format!("the seats seat {s}'s app sees"), || {
            fs::read_to_string(&out).ok().filter(|n| !n.is_empty())
        });
        assert_eq!(seen, expected, "seats seen by an app seat {s} launched");
    }
    let out = dir.join("seats-none");
    let status = wm.client("python3").env("GDK_BACKEND", "wayland").arg(&script).arg(&out).status().unwrap();
    assert!(status.success());
    assert_eq!(fs::read_to_string(&out).unwrap(), "1", "seats seen by an app no seat launched");
}

/// An app seat 1 launched that took one seat only, seat 1's (Zed takes the
/// last it sees): seat 0's clicks and keys reach it through seat 1's
/// pointer and keyboard, and seat 1's own still do. Seat 0 leaving it with
/// a shortcut (Mod+Left or Right) leaves no key held in the app it goes to;
/// seat 1's keyboard goes back to its own window after; seat 0's scroll goes
/// where seat 0's pointer is, though seat 1 moved its own; and a drag out of
/// seat 0's own app ends there.
fn carried_input(wm: &Wm, dir: &Path) {
    let exe = std::env::current_exe().unwrap();
    let Some(app) = exe.ancestors().map(|d| d.join("examples/one_seat")).find(|p| p.exists()) else {
        eprintln!("carried input: skipped, needs the one_seat example (built by a plain `cargo test`)");
        return;
    };
    let all = |tree: &Value| -> Vec<Value> {
        tree["workspaces"].as_array().unwrap().iter().flat_map(|ws| ws["windows"].as_array().unwrap().clone()).collect()
    };
    let window = |tree: &Value, id: u64| all(tree).into_iter().find(|w| w["id"] == id);
    // An app's log but its releases (checked on their own).
    let lines = |log: &Path| -> Option<Vec<String>> {
        Some(fs::read_to_string(log).ok()?.lines().filter(|l| *l != "release").map(String::from).collect())
    };
    let read = |log: &Path, want: usize| {
        wait_for("an app's input", || {
            let lines = lines(log)?;
            (lines.len() >= want).then_some(lines)
        })
    };
    // Each seat's one-seat app, opened where the seat is (and focused there).
    let open = |s: usize, name: &str, extra: &str| {
        let log = dir.join(format!("{name}.log"));
        let _ = fs::remove_file(&log);
        let before = focus(&wm.tree(), s);
        let pid = spawn_tracked(wm, s, dir, name, &format!("{} {} {extra}", app.display(), log.display()));
        let id = wait_for("a one-seat window", || {
            let tree = wm.tree();
            let id = focus(&tree, s).filter(|&id| Some(id) != before)?;
            window(&tree, id).filter(|w| w["app_id"] == "one-seat" && w["configured"] == true).map(|_| id)
        });
        (log, pid, id)
    };
    let back = focus(&wm.tree(), 0).unwrap();
    let (log, pid, id) = open(1, "one-seat", "");
    let settled = || wait_for("seat 0's view to settle", || (seat(&wm.tree(), 0)["animating"] == false).then_some(()));
    wm.msg(&format!("seat 0 focus-window {id}"));
    settled();
    let tree = wm.tree();
    let (x, y) = center(&tree, 0, &window(&tree, id).unwrap());
    wm.msg(&format!("seat 0 click {x} {y}"));
    assert_eq!(read(&log, 1), ["button"], "seat 0's click, through seat 1's pointer");
    wm.msg("seat 0 key a");
    assert_eq!(read(&log, 2)[1], "key 30 mods 0", "seat 0's key, through seat 1's keyboard");
    let (x1, y1) = center(&tree, 1, &window(&tree, id).unwrap());
    wm.msg(&format!("seat 1 click {x1} {y1}"));
    assert_eq!(read(&log, 3)[2], "button", "seat 1's own click");

    // Seat 0's own app next to it; Mod goes down in seat 1's app, and
    // Mod+Left (or Right) takes seat 0 to its own before Mod comes up.
    let (mine, my_pid, my_window) = open(0, "one-seat-0", "");
    wm.msg(&format!("seat 0 focus-window {id}"));
    settled();
    let tree = wm.tree();
    let x = |id: u64| window(&tree, id).unwrap()["x"].as_i64().unwrap();
    let side = if x(my_window) < x(id) { "Left" } else { "Right" };
    wm.msg(&format!("seat 0 key Mod+{side}"));
    assert_eq!(focus(&wm.tree(), 0), Some(my_window), "Mod+{side} took seat 0 to its own app");
    wm.msg("seat 0 key a");
    assert_eq!(read(&mine, 1), ["key 30 mods 0"], "no modifier held in the app seat 0 went to");

    // Seat 1 at work in another app of its own: seat 0's key in the first
    // leaves seat 1's next key where seat 1 is.
    let (other, other_pid, other_id) = open(1, "one-seat-1b", "");
    wm.msg(&format!("seat 0 focus-window {id}"));
    settled();
    let tree = wm.tree();
    let (x, y) = center(&tree, 0, &window(&tree, id).unwrap());
    wm.msg(&format!("seat 0 pointer {x} {y}"));
    wm.msg("seat 0 key a");
    assert_eq!(read(&log, 5)[4], "key 30 mods 0", "seat 0's key, through seat 1's keyboard");
    wm.msg("seat 1 key b");
    assert_eq!(read(&other, 1), ["key 48 mods 0"], "seat 1's key, in the window seat 1 focuses");
    // Seat 1 moves its pointer onto its other app; seat 0's scroll still
    // goes where seat 0's pointer is.
    wait_for("seat 1's view to settle", || (seat(&wm.tree(), 1)["animating"] == false).then_some(()));
    let tree = wm.tree();
    let (x1, y1) = center(&tree, 1, &window(&tree, other_id).unwrap());
    wm.msg(&format!("seat 1 pointer {x1} {y1}"));
    wm.msg("seat 0 scroll 0 1");
    assert_eq!(read(&log, 6)[5], "axis", "seat 0's scroll, where seat 0's pointer is");
    assert_eq!(lines(&other).unwrap().len(), 1, "nothing to seat 1's other app");
    assert_eq!(lines(&log).unwrap().iter().filter(|l| *l != "axis").count(), 5, "seat 1's key not in the first");

    // Seat 0's own app floating over seat 1's: a drag from it out onto seat
    // 1's ends (its release) in seat 0's, and seat 0's next click there
    // reaches seat 1's.
    let (float, float_pid, float_id) = open(0, "one-seat-float", "fixed");
    settled();
    let tree = wm.tree();
    let float_window = window(&tree, float_id).unwrap();
    assert_eq!(float_window["floating"], true, "a fixed size floats");
    let (fx, fy) = center(&tree, 0, &float_window);
    let out = fx + float_window["width"].as_i64().unwrap() / 2 + 100;
    wm.msg(&format!("seat 0 drag {fx} {fy} {out} {fy}"));
    let drag = wait_for("the drag in the float", || fs::read_to_string(&float).ok().filter(|t| t.lines().count() >= 2));
    assert_eq!(drag, "button\nrelease\n", "the drag's press and release, both in the float");
    let before = lines(&log).unwrap().len();
    wm.msg(&format!("seat 0 click {out} {fy}"));
    assert_eq!(read(&log, before + 1)[before], "button", "seat 0's click after the drag, in seat 1's app");
    assert_eq!(fs::read_to_string(&float).unwrap(), drag, "nothing more to the float");
    kill(&float_pid);
    kill(&other_pid);
    kill(&pid);
    kill(&my_pid);
    wm.msg(&format!("seat 0 focus-window {back}"));
}

/// Seat 1, driven only through `wm msg` (as an agent's would be), works a GTK app: typing
/// in its layout (refusing what it can't type), combos, right and double
/// clicks, wheel notches, a drag, and going to a window by id.
fn remote_input(wm: &Wm, dir: &Path) {
    if !has_gtk4() {
        eprintln!("agent input: skipped, needs python3 with GTK 4");
        return;
    }
    let out = |name: &str| dir.join(format!("agent-{name}"));
    let script = dir.join("agent.py");
    fs::write(
        &script,
        format!(
            r#"import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
def note(name, text):
    open({dir:?} + "/agent-" + name, "w").write(str(text))
Gtk.init()
window = Gtk.Window(title="e2e-agent")
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
entry = Gtk.Entry()
entry.connect("activate", lambda e: note("entered", e.get_text()))
area = Gtk.DrawingArea(hexpand=True, vexpand=True)
click = Gtk.GestureClick(button=0)
def pressed(gesture, n, x, y):
    button = gesture.get_current_button()
    if button == 3: note("right", n)
    elif button == 1 and n == 2: note("double", n)
click.connect("pressed", pressed)
area.add_controller(click)
scrolled = [0.0]
scroll = Gtk.EventControllerScroll(flags=Gtk.EventControllerScrollFlags.VERTICAL)
def scrolling(c, dx, dy):
    scrolled[0] += dy
    note("scroll", scrolled[0])
    return True
scroll.connect("scroll", scrolling)
area.add_controller(scroll)
drag = Gtk.GestureDrag()
drag.connect("drag-end", lambda g, x, y: note("drag", "%d,%d" % (x, y)))
area.add_controller(drag)
box.append(entry)
box.append(area)
window.set_child(box)
window.present()
GLib.MainLoop().run()
"#,
            dir = dir.display().to_string()
        ),
    )
    .unwrap();
    let pid = spawn_tracked(wm, 1, dir, "agent", &format!("env GDK_BACKEND=wayland python3 {}", script.display()));
    let window = wait_for("the app's window", || titled(&wm.tree(), "e2e-agent"));
    let id = window["id"].as_u64();
    wait_for("seat 1 on it", || (focus(&wm.tree(), 1) == id).then_some(()));
    let read = |name: &str| wait_for(name, || fs::read_to_string(out(name)).ok());

    // Typing: a character the layout lacks is refused, and nothing typed.
    let reply = wm.try_msg("seat 1 type añb").unwrap();
    assert_eq!(reply["ok"], false, "the us layout can't type ñ: {reply}");
    wm.msg("seat 1 type Hello, World! (1+1=2) ~_~");
    wm.msg("seat 1 key Return");
    assert_eq!(read("entered"), "Hello, World! (1+1=2) ~_~");
    fs::remove_file(out("entered")).unwrap();
    wm.msg("seat 1 key ctrl+a");
    wm.msg("seat 1 type replaced");
    wm.msg("seat 1 key Return");
    assert_eq!(read("entered"), "replaced", "ctrl+a selected it all");

    // The pointer, low in the window: the drawing area.
    let tree = wm.tree();
    let window = titled(&tree, "e2e-agent").unwrap();
    let (x, y) = center(&tree, 1, &window);
    let y = y + window["height"].as_i64().unwrap() / 4;
    wm.msg(&format!("seat 1 click right {x} {y}"));
    assert_eq!(read("right"), "1");
    wm.msg(&format!("seat 1 double-click {x} {y}"));
    assert_eq!(read("double"), "2");
    wm.msg(&format!("seat 1 scroll 0 3 {x} {y}"));
    wait_for("three notches down", || (fs::read_to_string(out("scroll")).ok()? == "3.0").then_some(()));
    let _ = fs::remove_file(out("drag"));
    wm.msg(&format!("seat 1 drag {x} {y} {} {}", x + 50, y + 20));
    assert_eq!(read("drag"), "50,20");

    // Away to another workspace, and back to the window by its id.
    wm.msg("seat 1 workspace 7");
    assert_ne!(focus(&wm.tree(), 1), id);
    wm.msg(&format!("seat 1 focus-window {}", id.unwrap()));
    assert_eq!(focus(&wm.tree(), 1), id);
    assert_eq!(wm.try_msg("seat 1 focus-window 99999").unwrap()["ok"], false);
    kill(&pid);
}
