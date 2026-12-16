# Agent notes

wm is a scrolling Wayland compositor in Rust on smithay. It replaced scroll
(sway-scroll) in Misu (`/opt/misu`). scroll has one global
`animations_enable`, and a refocus by another seat restarts its animations.
So several seats and animations don't work together there, and Misu's old
`misu-ai-*` scripts needed workarounds. wm is built for both: several seats,
so several people (or agents) work at once, each with their own animations.

`README.md` tells what wm does and how to run it. This file tells how to work
on it, and its status. Each module's header (`//!`) tells how that part
works; this file doesn't repeat it.

## Working on it

```sh
mise install                                   # Rust, pinned in mise.toml
/usr/bin/mise exec -- cargo test               # unit + e2e
/usr/bin/mise exec -- cargo test --test unit layout::   # one subject of the unit tests
/usr/bin/mise exec -- cargo test --test e2e
/usr/bin/mise exec -- cargo clippy --all-targets
```

- After every change, `cargo test` must pass, clippy must be clean and
  `cargo fmt --check` too (`rustfmt.toml`: 120 columns).
- Add a test for each fix: in `tests/unit.rs` (one module per subject: the
  layout with fake windows, animations, screens, the socket's commands and
  events, the options), or a step in `tests/e2e.rs` driven through `wm msg`.
- `tests/e2e.rs` runs wm nested in a headless cage with foot windows (nothing
  shows on screen) and checks it through the socket. It covers focus and
  scrolling, seats, screens, workspaces, closing, quitting, a restart that
  restores the apps, and the features in Status. Without `cage` and `foot`
  it is skipped. It leaves logs and a screenshot in `target/tmp/e2e/`. It
  doesn't test the DRM backend.
- Don't start wm another way from an agent: nested, it opens a window on the
  user's screen.
- Inside a wm session, run the e2e binary outside the session's process tree:
  `systemd-run --user --pipe --wait --same-dir -E PATH="$PATH" <binary>`.
  wm finds a client's seat from `WM_LAUNCH_SEAT` in its ancestors, so a
  nested wm in the tree takes the test's clients for seat 0's.
- `references/` (git-ignored) has niri (scrolling layout and animations on
  smithay), smithay (the pinned revision), cosmic-comp, scroll, sway, wlroots
  and Hyprland. Before you invent, check smithay's semantics and how niri
  solves the problem.
- Keep it small: few files, few lines, no features beyond what is asked.
- Never commit or push until the user checked the change and asked for it,
  every time.
- Explain wm as several people working at once, not as an "AI desk".

## Design (decided; change only for a concrete flaw)

- **Seats** are users. Each seat has its own pointer, keyboard focus,
  workspace, scroll view of each workspace, animation setting and color. A
  seat that no screen shows keeps working. Nested, the host's input drives
  one seat (`next-seat` switches).
- **Animations are per seat**: a seat's changes animate when its animations
  are on and a screen shows it. An `Anim` retargets from its current value
  and never restarts. A seat that no screen shows sees no animation, even
  another seat's on the same workspace: its clicks and screenshots use where
  things are headed (`State::placed`, `Workspace::settled_rects`).
- **Columns are as wide as the screen** (`DEFAULT_WIDTH` 1.0): one app per
  screen, scrolled between. Column windows are told they are tiled on every
  side (xdg `tiled_*` states), so they fill the column exactly: foot then
  doesn't round itself down to whole character cells, nor resize when its
  font changes. A window that still commits less than its column is centered
  in it, each way (`layout::fit_in`); a bigger one is cut to it. Other apps
  that apps open tile too, except:
  - a toplevel with a parent (xdg `set_parent`: a dialog) floats centered
    over its parent at 3/4 of the screen each way, within the sizes it
    allows (`layout::dialog_size`, `Workspace::floats`). It follows its
    parent in every seat's view and gives focus back to it when it closes;
  - a toplevel with no parent and one fixed size (min == max: polkit's
    prompt) at most 3/4 of the screen wide floats at that size, centered on
    its seat's screen, and cut to the screen's height (Steam's offers
    window) (`layout::fixed_dialog`);
  - a Chromium extension's window floats (`layout::extension_window`:
    Brave's Bitwarden popup).
- **Full screen** is a column's. Its window takes the whole screen
  (`Workspace::screen`, not the area the bar leaves), from the screen's
  corner when a view has the column at its edge. The column's room is the
  screen less the gaps, so neighbors stay off screen. The view of the seat
  that asks snaps there.
  - While a seat's view is covered (`Workspace::covered`), wm doesn't draw
    or hit Top layer surfaces (the bar). It still draws Overlay ones.
  - Every backend draws a screen through `State::screen_elements` (shared
    with screenshots and capture), not the `Space`, which would put Top
    layers over it.
  - A window that an agent seat launched gets full screen in its own place
    (`layout::WindowedFullscreen`): the app is told it is full screen, but
    it keeps its tile, so an agent's app never covers a screen.
- **Menus** (xdg popup grabs) are per seat. The client names the seat
  (`grab`'s `wl_seat`), and wm holds only that seat's pointer and keyboard
  (`SeatData::menu`).
  - GTK 4 names its first seat (seat 0) whichever seat clicked. So in an app
    an agent seat started, the grab goes to that seat while its pointer or
    keyboard is in the app; seat 0 stays free. GTK then closes the menu only
    on seat 0's click outside it: the agent picks an item or presses Escape.
  - Smithay closes a menu on a click on another client's surface. A click
    inside the same app is the app's (GTK closes its popover).
  - wm lets go of a closed menu's grab each frame (`end_menus`), not on the
    seat's next event.
  - When a seat's focus moves elsewhere (window, workspace, layer surface),
    its menus close (`update_keyboard`).
- **Clicks** focus without scrolling. Keyboard and explicit moves reveal the
  window in that seat's view.
- **Screens** have an incrementing `ScreenId`. Make, model and serial (and
  the connector for twins or no serial) only recognize a monitor that comes
  back. Unplugged screens float with their workspaces. A screen has an
  optional `viewer` seat and shows its workspace (else its first). Each
  screen has its own `Space`.
- **Workspaces** have stable ids in one HashMap. Each screen holds an ordered
  Vec of ids, made on demand.
- **Launching**: `spawn` sets `WM_LAUNCH_SEAT`, starts the child in its own
  session and notes its pid.
  - The seat of a new window is the one that launched its client: the client
    process or its nearest ancestor (`/proc/<pid>/stat`) that wm spawned or
    whose `/proc/<pid>/environ` has the variable. So a window opens on its
    launcher's workspace, also through `setsid -f` and in Chromium-based
    apps, which overwrite their environ.
  - A client sees its launcher's `wl_seat` and seat 0's. A client no seat
    launched (D-Bus, systemd) is seat 0's and sees only seat 0's
    (`seat_visible`). The desktop portal's backends see every seat
    (`shares_seats`), so a dialog over a seat's window answers that seat.
  - An app that took one of those seats only, not seat 0's (Zed takes the
    last), still gets seat 0's input: `State::carrier` sends seat 0's
    pointer events through that seat's pointer and its keys through that
    seat's keyboard, on a source of their own (`SeatData::carried_source`).
    The carrier's own pointer position comes back when seat 0's leaves; its
    arrow is hidden meanwhile.
  - Seat 0's own keyboard still gets every key, so a window it reaches with
    a carried key held (Super+2 out of Zed) gets the release.
  - Each button's release goes where its press went: a drag started through
    the carrier stays carried (`SeatData::carried_buttons`), and one started
    in seat 0's own app stays seat 0's.
  - When seat 0's carried keys are up, the carrier's keyboard goes back to
    the carrier's own focus. A scroll first points the carrier's pointer
    back where seat 0's is.
  - Only seat 0 borrows, so an agent never moves the user's pointer.
    `examples/one_seat.rs` is such an app for the e2e run.
- **Control socket** (path in README): one plain-text line in, one JSON line
  out. `subscribe` keeps the connection and streams events. wm finds them by
  a diff of a snapshot of seats, screens and windows, at most once a frame
  (16 ms; a timer catches a turn's last change). wm writes the session file
  at most once a second, and on exit.
- **One thread**: calloop serializes everything, so seats can't race.
- **On time under load** (measured with agents' apps busy on every CPU):
  - the thread is realtime: `SCHED_RR` 10 from rtkit, `RLIMIT_RTTIME`
    200 ms, reset on fork (`main.rs`, `realtime`);
  - the GPU context has high priority;
  - apps start in their own session (`own_session`), so each has its own
    CPU group;
  - a window that no screen shows gets at most 10 frame callbacks a second
    on a seat's workspace, and 1 a second elsewhere;
  - the pointer is on the cursor plane;
  - the release build uses fat LTO.

  The misses in `wm msg stats` tell how long a draw took, how much of it wm
  ran (`cpu_ms`) and how long it waited for a CPU (`queued_ms`).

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
| `src/protocols/handlers.rs` | Wayland protocol handlers; clipboards (primary selection, wlr/ext data control); ext-idle-notify and idle inhibit, per seat |
| `src/protocols/layers.rs` | layer shell: bars, launchers, their room and focus |
| `src/protocols/capture.rs` | ext-image-copy-capture, foreign toplevel list |
| `src/protocols/screencopy.rs` | wlr-screencopy, for recorders without ext capture (wf-recorder) |
| `src/protocols/decorations.rs` | xdg-decoration (always server side), borders, squircle corners, `colors` |
| `src/protocols/activation.rs` | xdg-activation: per-seat tokens, `State::activate` |
| `src/protocols/lock.rs` | ext-session-lock: lock surfaces, input and drawing while locked |
| `src/protocols/xwayland.rs` | xwayland-satellite: display, `DISPLAY`, restarts |
| `src/session.rs` | `--session`/`--restore`: the apps with windows, kept in a file and started again |
| `tests/unit.rs`, `tests/e2e.rs` | tests |

## Status

Tests: 76 unit plus the e2e run; clippy and `cargo fmt` clean.

wm replaced scroll in six steps. Each step was tested in Misu's KVM VM
(`/opt/misu/test/vm.sh`, see Misu's `AGENTS.md`) before the next:

1. The DRM/libinput backend (`--backend drm`; winit is the default).
2. The layer shell.
3. Bindings and a config file.
4. Drawing a seat that no screen shows (`wm msg seat N screenshot FILE`).
5. Capture, full screen, menus, decorations and the rest below.
6. The port of Misu (`modules/wm/`).

How each feature works is in its module's header. What is tested, and where:

| Feature | Module | Tested |
|---|---|---|
| DRM backend: libseat pause and resume, VT switching, devices by name, GPU and connector hotplug, damage tracking, mode changes, stable screen ids | `backend/udev.rs` | VM (virtio-gpu): input and connector hotplug, two outputs, all outputs off, VT recovery, zero frames when idle, clean shutdown; a unit test for card renumbering |
| linux-dmabuf client buffers | `backend/dmabuf.rs` | e2e: Chromium's Mesa dmabufs on this laptop's Intel GPU |
| Layer shell: exclusive zones, per-seat keyboard focus (`Exclusive` to the launching seat, `OnDemand` to the clicking one) | `protocols/layers.rs` | e2e: a Quickshell bar's room, fuzzel's focus |
| Config file (typed structs read by serde; `colors` and `input` merged over wm's own) and bindings (one grammar with `wm msg`; `reload` keeps seats and the backend) | `lib.rs`, `input/bindings.rs` | unit |
| A seat's screenshot | `backend/shot.rs` | e2e: seat 1 shot while no screen shows it |
| Tiled windows fill their column; a smaller one is centered | `layout.rs` | unit: centering; e2e: a default foot keeps its column's size when its font grows |
| Floating dialogs | `layout.rs` | e2e: a GTK 4 window and its dialog |
| Capture (ext-image-copy-capture, foreign toplevel list) and wlr-screencopy | `protocols/capture.rs`, `screencopy.rs` | e2e: `grim -o` against seat 0's screenshot, `grim -T` on seat 1's hidden window; VM: screen sharing through the portal (`test/portal-check.py`; needs portal 0.9) |
| Full screen | `layout.rs`, `state.rs` | e2e: the test bar, and clicks where it was |
| Menus per seat | `state.rs`, `protocols/handlers.rs` | e2e: a GTK popover holds seat 0 only, and a click outside ends it; one in seat 1's app holds seat 1, not seat 0; closing on a focus change is untested |
| Decorations: server side always, borders, squircle corners | `protocols/decorations.rs` | e2e: a corner is cut, border and all |
| Fractional scale (every surface's preferred scale is 1) | `protocols/handlers.rs` | e2e: Chromium's page reaches its window's corner at Brave's 0.9 scale |
| Opening animation | `backend/shot.rs` | — |
| Cursors: app surfaces, theme images, tints per seat; another seat's pointer shows only after it moved | `input/cursor.rs` | e2e: seat 1's red arrow; an unused seat 1 pointer is absent |
| Input settings: xkb, repeat, touchpad and mouse options, focus follows mouse | `input/settings.rs` | e2e: focus follows mouse; libinput options need the VM or the laptop |
| Touchpad gestures (all for apps; wm takes no swipes) | `input/mod.rs` | laptop only |
| Screen settings: order, modes, off, laptop panel and lid | `screens.rs` | unit; modes and the lid need the VM or the laptop |
| Session lock | `protocols/lock.rs` | e2e: its own locker (`tests/locker.rs`): lock, refusal, crash, takeover, unlock |
| Clipboard: primary selection, wlr and ext data control (history stays in cliphist) | `protocols/handlers.rs` | e2e: copy and paste per seat with wl-clipboard |
| Idle notify, per seat | `protocols/handlers.rs` | e2e: swayidle on each seat; seat 0 idles while seat 1 moves |
| Idle inhibit: an inhibitor on a screen holds the seats on its workspace | `protocols/handlers.rs` | unit: the seats that see a workspace; e2e: `examples/one_seat.rs inhibit` keeps seat 0 awake while seat 1 idles, and seat 0 idles with it hidden or gone |
| xdg-activation: per-seat tokens; a launch's late self-activation doesn't pull the seat back | `protocols/activation.rs` | e2e: a single-instance GTK app relaunched from another workspace |
| Focus previous (`focus previous`; unbound by default) | `state.rs` | unit |
| Remote input for any seat: keys, typing, clicks, scroll, drag | `ipc/remote.rs` | e2e: a GTK app driven as seat 1 |
| XWayland through xwayland-satellite (one X11 seat: satellite's launch seat; satellite needs wp_viewporter and panics without it) | `protocols/xwayland.rs` | e2e: GTK on X11 with a dialog; fails if satellite is installed but not serving |
| Session restore | `session.rs` | e2e: a restart restores the apps |

Not done:

- Shadows, gamma (`wlr-gamma-control`), dma-buf capture targets, a
  sway-compatible IPC, config includes, a subscription event
  for the lock (`tree` has `locked`), a bar per seat.
- No float toggle and no width presets: columns stay the screen's width
  (decided).
- X11 apps started in the first moments may miss satellite: niri gives
  satellite sockets bound in advance; wm doesn't.
- Multi-GPU drawing is out of scope: one Intel GPU drives the panel and every
  port. wm handles a GPU's hotplug, but doesn't draw across two.

Known and left for now:

- The pinned smithay's libseat notifier unwraps dispatch errors, so losing
  seatd can panic (seen at guest poweroff with wm still running). Stop wm
  before seatd; an orderly IPC quit works. A fix needs a smithay change.
- Nested, the seat the host drives can end up on a virtual screen that
  nobody sees.
