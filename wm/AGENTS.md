# Agent notes

wm is a scrolling Wayland compositor in Rust on smithay, written to replace
scroll (sway-scroll) in Misu (`/opt/misu`). scroll has one global
`animations_enable`, and another seat refocusing restarts its animations, so
several seats and animations don't work together there; Misu's old `misu-ai-*`
scripts needed workarounds for that. wm is built around both: several
seats, so several people (or agents) can work at once, with animations per
seat.

`README.md` describes what it does and how to run it; this file is how to
work on it, and its status.

## Working on it

```sh
mise install                                   # Rust, pinned in mise.toml
/usr/bin/mise exec -- cargo test               # unit + e2e
/usr/bin/mise exec -- cargo test --test unit layout::   # one subject of the unit tests
/usr/bin/mise exec -- cargo test --test e2e
/usr/bin/mise exec -- cargo clippy --all-targets
```

- `cargo test` must pass and clippy must be clean after every change. Add a
  test for each fix: `tests/unit.rs` (a module per subject: the layout with
  fake windows, animations, screens, the socket's commands and events, the
  options) or a step in `tests/e2e.rs` driven through `wm msg`.
- `tests/e2e.rs` runs wm nested in a headless `scroll` with foot windows,
  nothing on screen, and checks it through the socket: focus and scrolling,
  a second seat launching on its own workspace off screen (through a
  forking launcher), two seats with their own views of one workspace,
  clicks after a scroll, a seat's animations on and off, workspaces,
  closing, reaping, a second screen that draws only its own windows,
  unplugging one (its workspace floats, its viewer moves), taking a
  floating workspace over, plugging it back, a new screen for an unseen
  seat, quitting, that a wm inside another leaves the outer socket alone,
  no command pausing a seat (only a hand on the bar, checked in the VM), seat 0's
  input reaching an app that took seat 1's only, a restart that restores the session's apps,
  and what Status lists per feature. It is skipped without `scroll` and `foot`, leaves
  logs and a screenshot in `target/tmp/e2e/`, and doesn't exercise the DRM
  backend. Don't start wm any other way from an agent: nested, it
  opens a window on the user's screen. Inside a wm session, run it outside
  the session's process tree (`systemd-run --user --pipe --wait --same-dir
  -E PATH="$PATH" <the e2e binary>`): wm finds a client's seat from
  `WM_LAUNCH_SEAT` in its ancestors, so the nested wm would take the test's
  clients for seat 0's and show them only that seat.
- `references/` (git-ignored) has niri (scrolling layout and animations on
  smithay), smithay (the pinned revision),
  cosmic-comp, scroll, sway, wlroots and Hyprland. Check smithay semantics and
  how niri solves a problem there before inventing.
- Keep it small: few files, few lines, no features beyond what's asked.
- Never commit or push until the user has checked the change and asked for
  it, every time.
- Explain it as several people working at once, not as an "AI desk".

## Design (decided; change only for a concrete flaw)

- **Seats** are users. Each has its own pointer, keyboard focus, workspace,
  scroll view of each workspace, animation setting and color. Seats not on a
  screen keep working there. Nested, the host's input drives one seat
  (`next-seat` switches).
- **Animations are per seat**: a seat's changes animate when it has them on
  and a screen shows it. An `Anim` retargets from its current value and never
  restarts.
- **Columns are as wide as the screen** (`DEFAULT_WIDTH` 1.0): one app per
  screen, scrolled between. A toplevel with a parent (xdg `set_parent`: a
  dialog) floats centered over it at 3/4 of the screen each way, within
  the size range it allows (`layout::dialog_size`; `Workspace::floats`),
  follows it in every seat's view, and gives focus back to it on close.
  A toplevel without a parent but with one fixed size (min == max:
  polkit's prompt) floats too, centered on its seat's screen at that size
  (`layout::fixed_size`), and so does a Chromium extension's window
  (`layout::extension_window`: Brave's Bitwarden popup). Other apps opened
  by apps still tile.
- **Full screen** is a column's: its window takes the whole screen
  (`Workspace::screen`, not the area the bar leaves) from the screen's
  corner when a view has the column at its edge, and the column's room is
  the screen less the gaps, so neighbors stay off screen. The seat that
  asks has its view snapped there. While a seat's view is covered
  (`Workspace::covered`), Top layer surfaces (the bar) are neither drawn
  nor hit; Overlay ones still are. Every backend draws a screen through
  `State::screen_elements` (shared with screenshots and capture), not the
  `Space`, which would put Top layers over it.
- **Menus** (xdg popup grabs) are per seat: the client names the seat
  (`grab`'s `wl_seat`), and only that seat's pointer and keyboard are
  held (`SeatData::menu`). Smithay closes a menu on a click on another
  client's surface; one inside the same app is the app's (GTK closes its
  popover). A closed menu's grab is let go each frame (`end_menus`), not
  with the seat's next event, and a seat's focus moving elsewhere (window,
  workspace, layer surface) closes its menus (`update_keyboard`).
- **Clicks** focus without scrolling; keyboard and explicit moves reveal the
  window in that seat's view.
- **Screens** have an incrementing `ScreenId`; make, model and serial (plus
  the connector for twins or no serial) only recognize a returning monitor.
  Unplugged screens float with their workspaces. A screen has an optional
  `viewer` seat and shows its workspace (else its first). Each screen has its
  own `Space`.
- **Workspaces** have stable ids in one HashMap; each screen holds an ordered
  Vec of ids, made on demand.
- **Launching**: `spawn` sets `WM_LAUNCH_SEAT`, starts the child in its own
  session and notes its pid.
  A new window's client process, or its nearest ancestor (via
  `/proc/<pid>/stat`), that wm spawned or whose `/proc/<pid>/environ` has
  the variable names the seat, so a window opens on its launcher's
  workspace, even through `setsid -f` and in Chromium-based apps, which
  overwrite their environ. A client sees its launcher's `wl_seat` and seat
  0's; one no seat launched (D-Bus, systemd) is seat 0's and sees only
  seat 0's (`seat_visible`); the desktop portal's backends see every seat
  (`shares_seats`), so a dialog over a seat's window answers that seat. An app that took one of those seats only, not
  seat 0's (Zed takes the last), still gets seat 0's input: `State::carrier`
  sends seat 0's pointer events through that seat's pointer (whose own
  position comes back when seat 0's leaves; its arrow is hidden meanwhile)
  and its keys through that seat's keyboard on a source of their own
  (`SeatData::carried_source`). Seat 0's own keyboard still gets every key,
  so a window it reaches holding a carried key (Super+2 out of Zed) gets the
  release. Each button's release goes where its press went: a drag started
  through the carrier stays carried (`SeatData::carried_buttons`), one
  started in seat 0's own app stays seat 0's. Once seat 0's carried keys are
  up, the carrier's keyboard goes back to the carrier's own focus; a scroll
  first points the carrier's pointer back where seat 0's is. Only seat 0
  borrows, so an agent never moves the user's pointer. `examples/one_seat.rs` is such an app for the
  e2e run.
- **Control socket** (path in README): one plain-text line in, one JSON line out.
  `subscribe` keeps the connection and streams events, found by diffing a
  snapshot of seats, screens and windows at most once a frame (16 ms; a
  timer catches a turn's last change). The session file is written at
  most once a second, and on exit.
- **One thread**: calloop serializes everything, so seats can't race.
- **On time under load** (measured with agents' apps busy on every CPU):
  the thread is realtime (`SCHED_RR` 10 from rtkit, `RLIMIT_RTTIME` 200 ms,
  reset on fork; `main.rs` `realtime`), the GPU context high priority,
  apps started in their own session (`own_session`: their own CPU group),
  windows no screen shows get frame callbacks at most 10 a second on a
  seat's workspace and once a second elsewhere, the pointer is on the
  cursor plane, and the release build is fat-LTO. `wm msg stats` misses
  say how long a draw took, how much of it wm ran (`cpu_ms`) and waited
  for a CPU (`queued_ms`).

## Where things are

| File | What |
|---|---|
| `src/main.rs` | startup; the rest is a library for the tests |
| `src/lib.rs` | module list, options and the config file |
| `src/state.rs` | State: seats, screens, workspaces, windows, focus |
| `src/layout.rs` | columns, per-seat views, `Anim` |
| `src/screens.rs` | `screens`: modes, order, off, laptop panels |
| `src/ipc/mod.rs` | socket, `wm msg`, `tree`, events |
| `src/ipc/remote.rs` | remote input through `wm msg`: keys, typing, clicks, scroll, drag |
| `src/input/mod.rs` | input routing, `Action` |
| `src/input/bindings.rs`, `config.json` | key combos, default bindings |
| `src/input/cursor.rs` | xcursor theme, per-seat cursors, tints |
| `src/input/settings.rs` | `input`: xkb, repeat, libinput options, focus follows mouse |
| `src/backend/winit.rs` | nested backend and rendering |
| `src/backend/udev.rs` | DRM/libinput backend, libseat lifecycle, GPU/output hotplug |
| `src/backend/dmabuf.rs` | linux-dmabuf: formats, deferred imports |
| `src/backend/shot.rs` | the scene both backends draw; a seat's view drawn off screen, as a PNG |
| `src/protocols/handlers.rs` | Wayland protocol handlers; clipboards (primary selection, wlr/ext data control); ext-idle-notify, per seat |
| `src/protocols/layers.rs` | layer shell: bars, launchers, their room and focus |
| `src/protocols/capture.rs` | ext-image-copy-capture, foreign toplevel list |
| `src/protocols/screencopy.rs` | wlr-screencopy, for recorders without ext capture (wf-recorder) |
| `src/protocols/decorations.rs` | xdg-decoration (always server side), borders, `colors` |
| `src/protocols/activation.rs` | xdg-activation: per-seat tokens, `State::activate` |
| `src/protocols/lock.rs` | ext-session-lock: lock surfaces, input and drawing while locked |
| `src/protocols/xwayland.rs` | xwayland-satellite: display, `DISPLAY`, restarts |
| `src/session.rs` | `--session`/`--restore`: the apps with windows, kept in a file and started again |
| `tests/unit.rs`, `tests/e2e.rs` | tests |

## Status

Tests: 72 unit plus the e2e run; clippy clean.

wm replaced scroll in six steps, each tested in Misu's KVM VM
(`/opt/misu/test/vm.sh`, see Misu's `AGENTS.md`) before the next: the
DRM/libinput backend, the layer shell, bindings and a config file, drawing
an unseen seat, capture and the rest below, and the port of Misu (its
`modules/wm/`: cargo install, the DRM session, seat command wrappers, wm
and foot matugen palettes, the bar subscribing directly; the old pointer
and helper plugins and the virtual-output workspace are gone).

Step 1 implementation: explicit `--backend drm` (winit remains the default),
libseat session pause/resume and VT switching, libinput devices mapped by
exact name through `--config FILE`, GPU/connector hotplug, and per-output DRM
compositors with damage tracking. Validated in Misu's KVM guest with virtio-gpu:
a terminal, keyboard, absolute/relative pointers, seat mapping, two outputs,
input/connector/GPU hotplug, all outputs disconnected, VT recovery, idle
damage (blank output submits zero frames over a two-second idle check) and
clean shutdown. GPU connector keys use stable device paths, so DRM card
renumbering preserves screen IDs (a regression test covers it). Live mode changes keep the screen
ID (VM: 1366x768 to 1024x768 and back), and at poweroff wm stops before
seatd. linux-dmabuf client buffers (`src/backend/dmabuf.rs`) work: the e2e run checks
Chromium's Mesa dmabufs are imported on this laptop's Intel GPU. wm targets this
laptop: one Intel GPU drives the panel and every port, so multi-GPU is out of
scope (hotplug of a GPU is handled, rendering across two is not).

Step 2: layer shell (`src/protocols/layers.rs`). Layer surfaces belong to a screen;
their exclusive zones shrink its workspaces' area (`Screen::area`, offset
in `Workspace::positions`/`targets`). Keyboard focus for them is per seat
(`SeatData::layer_focus`): `Exclusive` (fuzzel) goes to the launching seat
and survives clicks on windows; `OnDemand` goes to the clicking seat. The
e2e run checks a Quickshell bar's room and fuzzel's focus; Misu's real bar
runs in wm, and its `services/Wm.qml` follows `wm msg subscribe`. A bar
per seat is not implemented (one screen's layers are everyone's on it).

Step 3: bindings and a config file (README describes the file).
`Config::load` takes the defaults (`config.json`, compiled in), then the
file, then the flags; it rejects keys other than `modifier`, `seats`,
`ai_workspace`, `startup`, `devices`, `bindings`, `colors`, `xwayland`,
`input`, `screens`, `locked_bindings` and `uncaptured_layers`. Bindings
parse through `ipc::parse`, so one grammar with `wm msg`. Matching is exact
on Ctrl/Alt/Shift/Super with the unshifted keysym. `reload` keeps seats and
the backend. Misu's own bindings are in the parent modules/wm/config.json.
Unsupported actions (floating toggle, column sizes, jump and overview) are
omitted.

Step 4: `wm msg seat N screenshot FILE` draws seat N's own view (its
scroll position, its pointer and borders, its screen's layer surfaces) into an
offscreen texture with the next frame and writes a PNG; the reply waits
for it (`State::shots`, taken in each backend's frame by
`State::take_shots`; refused while the session is paused). `wm msg` makes
the path absolute. The e2e run shoots seat 1 while no screen shows it and
checks its window is in the picture.

Step 5 so far: full-width columns and floating dialogs (above); the e2e
run opens a GTK 4 window and a dialog for it (python3 with GTK 4).
Capture (`capture.rs`): `ext-image-copy-capture` with screen and window
sources and `ext-foreign-toplevel-list`, whose identifiers are the tree's
window ids. grim 1.5 and xdg-desktop-portal-wlr speak it; `screencopy.rs`
adds wlr-screencopy (v3, shm) for recorders that don't yet (wf-recorder).
A screen's capture is its
viewer's view (`State::view_elements`, shared with `shot.rs`) without the
config's `uncaptured_layers`, pointers
only when asked; a window's is the window alone at its geometry. Frames
are drawn with the backend's next frame into shm (BGRA from a GL
readback; no dma-buf targets yet) once something changed (a damage
tracker per session); a resize sends new constraints and fails the
frame. The e2e run checks `grim -o` against seat 0's screenshot and
`grim -T` on seat 1's unseen window. Screen sharing is checked in Misu's
VM (`test/portal-check.py` in the parent checkout): both the bar picker and
the fullscreen fuzzel fallback deliver a real PipeWire frame. Use upstream
portal 0.9; 0.8.4 overlaps initial frames.
Full screen (above): `wm msg fullscreen [on|off|toggle]`, `Mod+f`, and
xdg `set_fullscreen` (before the window shows too); the e2e run covers
the test bar and clicks through where it was.
Menus (above): the e2e run opens a GTK popover, checks seat 0 alone is
held, clicks outside it and checks the grab is gone and the window has the
keyboard back. Closing on a focus change is untested.
Decorations: xdg-decoration answers server side whatever the app asks,
so foot and Qt apps drop their title bars (GTK 4 doesn't speak
it and keeps its own). wm draws a `BORDER` (2 px) border in the gap round
each window, colored by the first seat focusing it (`colors.seats`, by
index, also the pointers'), else `colors.inactive`; none when full screen.
Each border goes just before its window in the elements, so a window over
it (full screen, a dialog) covers it. They replaced the focus marks.
`colors` is a config key (defaults in `config.json`); `reload` applies it.
Rounded corners (`RADIUS`, 8 px, Misu's scroll look): a window's own
surfaces are drawn through a texture shader that cuts them to its
geometry (`Rounded`, opaque regions less the corners), and the border is
a ring from a pixel shader (cached per window while its place and color
hold); popups aren't cut, full-screen windows are square. Shaders are
compiled once per renderer; if they fail, square and borderless. The e2e
run checks a corner is cut. Shadows: not yet.
wp_fractional_scale (`handlers.rs`): every surface's preferred scale is
1, as wm draws at 1×. Chromium needs it for a forced scale below 1 (Misu's
Brave at 0.9): without it, it drew a buffer that much smaller into its
window's corner; with it, it sizes the buffer to the window (wp_viewporter)
and lays out smaller inside. The e2e run checks Chromium's page reaches its
window's corner (helium-browser, brave-origin or chromium).
Opening: a window fades in and grows from 90% over `DURATION` from its
`MappedAt`, for a viewer that `animates` (`shot.rs`, `opening`).
Step 6, phase 1 (wm usable day to day, nested-tested like step 5, before
Misu moved over with no second session):
- Cursors (done): `SeatData::cursor` is the `CursorImageStatus` the app
  under the pointer set (`cursor_image`; `cursor-shape` gives names), reset
  to the default over nothing (`pointer_motion`). `State::pointers_of`
  draws them (in `view_elements`, so screens, screenshots and capture all
  have them; capture without pointers drops `Kind::Cursor`): a surface at
  its hotspot, or a theme image (`Cursors`, from `XCURSOR_THEME`/`SIZE`,
  animated frames, cached per name, frame and tint). Seats past 0 are
  tinted their color (white × color; the outline stays black); an app's
  own surface can't be. Nested, the host's cursor is hidden over the
  window. The e2e run checks seat 1's red arrow over the gap.
  Another seat's pointer is drawn once that seat has moved or clicked it
  (`SeatData::pointer_used`), so an idle seat (the agent's, parked at 0,0
  on its workspace) leaves no arrow; a seat always sees its own. The e2e
  run checks seat 1's unused pointer is absent from seat 0's view.
- Input settings (done): `Config::input` (`settings.rs`), defaults in
  `config.json`, the file's keys over them. Keyboards get the xkb config
  and repeat when seats are made (`Seats::add`; an unknown layout falls
  back to us) and on `reload`. libinput devices get touchpad or mouse
  options (a device with tap fingers is a touchpad) on `DeviceAdded`, and
  again when `State::input_generation` (bumped by `reload`) is newer than
  the backend's. Focus follows the mouse in `pointer_moved` (devices and
  `wm msg pointer`, not `refresh_pointer`, so columns scrolling under a
  still pointer don't move focus), never while a menu or layer surface
  holds the seat. The e2e run turns it on with `reload` and moves seat 0
  between a window and its dialog; libinput options are untested nested
  (no libinput there): VM or laptop.
- Touchpad gestures (done): `pointer-gestures`, all for apps (pinch to
  zoom; a hold stops Chromium's fling). wm takes no swipes (decided).
  Needs the laptop: nested has no gestures.
- Screen settings (done): `Config::screens` (`screens.rs`), a list
  matched by connector (`eDP-1`, `card1-eDP-1`) or identity. `State::connect`
  inserts a screen at its entry's place (`screen_rank`; unlisted ones last),
  `reload` re-sorts (`order_screens`). On DRM, `Gpu::connect` picks the
  listed mode (`choose_mode`: nearest refresh, else the highest) over the
  preferred one, and `Gpu::scan` leaves out connectors `State::screen_off`
  says are off (listed `off`, or a laptop panel while `lid_closed`),
  blanking (`DrmCompositor::clear`) and disconnecting them, so their screen
  floats and comes back as a returning monitor. `screen_generation`
  (bumped by `reload` and the libinput lid switch) makes the backend
  rescan. No scale (rendering is 1× throughout: `to_physical(1)`), no
  rotation and no positions beyond order (screens don't share a pointer
  space). Unit-tested; modes and the lid need the VM or laptop.
- Session lock (done): `lock.rs`, `State::locked`. Every seat is locked
  (the AI's too, by decision). While locked: `screen_elements` draws
  `lock_elements` (the screen's lock surface under its seats' pointers,
  `screen_pointers`); `update_keyboard` gives each seat its screen's lock
  surface, else the first screen's that has one; `surface_under` hits only
  lock surfaces, `window_under`/`layer_under` nothing; grabs and menus end
  (`relock_input`, also on unlock to restore focus). Bindings run only if
  their combo is in `Config::locked_bindings`; `handle_request` refuses all
  but tree/stats/help/reload (`subscribe` doesn't go through it); shots fail; window capture is blank. The lock is
  confirmed (`lock_frame_done`, from `take_shots`) after two frames. A
  live locker's lock refuses a second locker; a dead one's (smithay's
  Defunct) stays locked until a new locker takes over. The e2e run drives
  its own locker (`tests/locker.rs`, wayland-client) through lock,
  refusal, crash, takeover and unlock. Not yet: a subscription event for
  the lock (`tree` has `locked`).
- Clipboard (done): `Clipboard` in `handlers.rs` adds primary selection and both data
  controls (wlr, ext, with primary) over smithay's per-seat selections;
  `focus_changed` sets the primary focus with the data device's. History
  stays out of wm (cliphist from the session's `startup`). The e2e run
  copies and pastes per seat with wl-clipboard.
- Idle notify (done): in `handlers.rs`; `seat_active` on every keyboard,
  motion, button and axis input (devices and `wm msg`), per seat. The e2e
  run starts swayidle on each seat and checks seat 0 idles while seat 1
  moves, then resumes. No idle inhibit yet (Misu never idles out).
- xdg-activation (done): `activation.rs`. A client token is valid if its
  serial's seat has keyboard focus on the asking client since that serial
  (`token_seat`); the seat goes in the token's user data (`TokenSeat`).
  `Action::Spawn` sets `XDG_ACTIVATION_TOKEN` from `spawn_token` (expired
  tokens dropped there). `request_activation` (10 s, not while locked)
  calls `State::activate` (go to the window's workspace, or take it from a
  floating screen, and focus it revealed), except for a window mapped after
  the token (`MappedAt`): a launch's late self-activation would pull the
  seat back. The e2e run relaunches a single-instance GTK app from another
  workspace and checks a token-less present() moves nothing.
- Focus previous (done): `SeatData::previous`, set by `State::focus` when
  focus leaves a window still in a workspace (a closed one isn't kept).
  `focus previous` (`focus_previous`) activates it, crossing workspaces,
  and keeps where it came from as the next previous. Unbound by default
  (nested, Alt+Tab is Mod+Tab), and Misu doesn't bind it. Decided: no float
  toggle and no width presets; columns stay the screen's width.
- Remote input (done; for any seat, an agent's included): `remote.rs`, through `keyboard_input` and
  the pointer functions, so bindings and grabs apply. `key_for` finds a
  keysym's key and level in the seat's active layout (via the keymap
  under `with_xkb_state`); `type` adds Shift/AltGr and refuses the whole
  text if a character is missing. `drag` is paced on a calloop timer
  (10 × 15 ms) and replies when done (`serve`, like screenshots): motion
  arriving with the release in one batch, GTK ignores. `scroll` sends
  wheel notches (15 px, v120). `focus-window` = `activate`. The e2e run
  drives a GTK app as seat 1 through each.
- Phase 1 is done (no config includes). Later: gamma
  (`wlr-gamma-control`, for wlsunset; not needed yet), dma-buf capture, a
  sway-compatible IPC, shadows.
XWayland: through xwayland-satellite (Arch `extra`), not Smithay's X11
WM: each X11 window arrives as an xdg toplevel of satellite's own
connection, so layout, focus, borders, floating transients and capture
need nothing X11-specific. `start_xwayland` (from `main`, before any
thread) picks a display with neither `/tmp/.X11-unix/XN` nor a lock,
sets `DISPLAY`, starts `xwayland-satellite :N`; a thread waits on it, and
an exit after `STEADY` (10 s) restarts it, an earlier one turns X11 off.
Satellite needs `wp_viewporter` (added; it panics without). Off with
`"xwayland": false`; `wm msg tree` has `x_display`. X11 has one seat:
all X11 windows open on satellite's launch seat and only that seat's
input reaches them. Satellite connects at once, so X11 apps started in
the first moments may miss it (niri hands satellite pre-bound sockets
instead; not done). The e2e run opens GTK on its X11 backend with a
transient dialog, and fails if satellite is installed but not serving.
Step 5 is done but for shadows.

Known and left for now:

- The pinned Smithay libseat notifier unwraps dispatch errors: losing seatd
  can panic (observed during guest poweroff with wm still active). Stop wm
  before seatd; orderly IPC quit passes. Fixing daemon-loss handling needs
  a Smithay change.
- An unseen seat's view of a workspace can animate for 250 ms when a window
  closes or the screen resizes there (`Workspace::arrange` clamps all views
  with the shown seat's flag); fixing it needs the viewer in the layout.
- Nested, the host-driven seat can end up on a virtual screen nobody sees.
- `cargo fmt --check` fails (531 spots, long one-line `json!` calls): decide
  between `cargo fmt` and a `rustfmt.toml` with a wider `max_width`.
