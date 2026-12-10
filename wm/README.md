# wm

A scrolling Wayland compositor on [smithay](https://github.com/Smithay/smithay),
built around several seats on one screen:

- **Each seat is its own user**: its own pointer, keyboard focus, workspace,
  and scroll position, so several people can work at once. One seat is on
  screen; the others keep working on their own workspaces whether anyone sees
  them or not. Two seats on the same workspace each scroll their own view.
- **One app per screen**: each window gets a column as wide as the screen,
  and a workspace is a row of them to scroll along. Windows are told they
  are tiled, so they fill their column exactly (a terminal doesn't round
  itself to whole character cells, nor resize when its font changes); one
  that still comes out smaller is centered in it. A window an app opens
  for another of its windows (a dialog, a file picker) floats centered over
  that one at its own size instead. Full screen (`Mod+f`, or the app
  asking) a window covers the whole screen, bar and all. Apps leave
  their title bars to wm (GTK 4 ones keep theirs), and wm draws a 2px
  border round each window, with squircle corners (12px): the color of
  the seat focusing it, from the config file's `colors`. X11 apps run through xwayland-satellite
  (when it is installed) as ordinary windows. A menu holds
  the pointer and keyboard of the seat that opened it, and only that
  seat's.
- **Animations are per seat**: a seat's changes animate when it has them on
  and it is the one on screen; everything else happens at once. A change in
  the middle of an animation carries on from where it is, never restarts.
  Switching workspaces slides: a later one comes up from below, an earlier
  one down from above. A full-screen window covering the screen shows alone,
  without its neighbors' borders at its edges.
- **Screens are numbered** (1, 2, …) and recognized by make, model and serial
  (plus the connector for identical twins or a missing serial), so a monitor
  plugged back in, into any port, gets its number and workspaces back.
  Unplugged, a screen floats out of sight with its workspaces and windows as
  they were; whoever was looking at it moves to a screen left, seats working
  there unseen stay, and `take-workspace` brings a floating workspace over.
  Each screen shows the workspace of the seat looking at it, always one of
  its own, drawn with that seat's view; a screen nobody looks at shows its
  first. A new screen goes to a seat no screen shows, whose workspace comes
  over with it, and each screen draws only its own windows. A screen's
  workspaces are made on demand (Mod+5 on a screen with three makes the
  fourth and fifth).
- **Windows open where they were launched**: on the workspace of the seat
  whose command started them, which wm marks in the environment
  (`WM_LAUNCH_SEAT`) its processes inherit, through any double fork, and
  in the process ids it started (for apps that overwrite their environment,
  like Chromium-based ones). A window
  joins the layout when it first shows something, and leaves it when it
  unmaps.

[`AGENTS.md`](AGENTS.md) is how to work on it: building, tests, where
things are in the source, and its status.

## Run (nested in the current compositor)

```sh
mise install                  # Rust, pinned in mise.toml
cargo run -- -c foot          # opens a window; foot starts inside it
cargo run -- --seats 3 --mod super
```

Keys are bound in a JSON config file, `~/.config/wm/config.json` (or
`--config FILE`), over wm's own defaults in [`config.json`](config.json):
Mod+Return a terminal, Mod+f full screen, Mod+Left/Right focus, Mod+Shift+Left/Right move,
Mod+1…9 workspaces, Mod+Shift+1…9 take the window there, Mod+Tab the next
seat (nested), Mod+Ctrl+Shift+R reload. Nothing quits
wm from the keyboard: `wm msg quit` does, and `wm msg restart` quits with
status 75 for a session script to start wm again. With `--session FILE`
wm keeps the apps that have windows listed in FILE (command line, directory,
seat, screen, workspace number, column); started again with `--restore` too,
it opens them again in their places (`src/session.rs`). A bar can switch a
seat off: wm refuses its commands, all but `tree`, until it is switched on
again. wm takes `pause N` only from the process of the layer surface a
hand (a pointer device, not the socket) clicked in the last 3 seconds, once
per click, so no command switches a seat. `Mod` is
Alt nested (the host keeps Super) and Super on a VT; `--mod` or
`"modifier"` changes it.

```json
{
  "modifier": "super",
  "seats": 2,
  "startup": ["qs -c misu"],
  "devices": {"USB Keyboard": 1},
  "bindings": {
    "Mod+Return": "spawn foot",
    "Mod+Shift+q": "close; focus left",
    "Mod+w": null
  }
}
```

A binding runs `wm msg`'s commands (`;` between them) for the seat whose
keyboard pressed it; `null` unbinds a default. Keys are xkb keysym names, in
any case; `Shift+2` is written with `2`. Command-line flags go over the
file, and `reload` (or Mod+Ctrl+Shift+R) reads it again. `input` sets the
keyboard (`layout`, `variant`, `options`, `repeat_rate`, `repeat_delay`;
every seat's), touchpads and mice (`tap`, `drag`, `natural_scroll`, `dwt`,
`click_method`, `accel_speed`; libinput, on a VT) and
`focus_follows_mouse`; see `src/input/settings.rs`. `screens` (on a VT) lists
monitors by connector (`eDP-1`) or identity, each with an optional `mode`
(`"1366x768@60"`) and `off`; they go left to right in the list's order. A
laptop's panel turns off while its lid is closed. See `src/screens.rs`.

`uncaptured_layers` lists layer surfaces by namespace (`"misu-notifications"`)
that show on screen but are left out of screenshots, screen captures and
shares, and agents' screenshots.

Set `"ai_workspace": true` with at least two seats to make every seat from
1 an agent's: each stays on a workspace of its own, which the screens don't
number. Seat 1's is workspace 0: run `wm msg workspace 0` or bind that
command to show it. Pausing one agent seat (`pause`) pauses them all. For a
change to these settings, restart wm.

A session locker (swaylock, hyprlock: `ext-session-lock`) locks every seat,
an agent's too: screens show only the locker, every keyboard goes to it,
`wm msg` refuses all but `tree`, `stats`, `help`, `subscribe` and `reload`, and
screenshots fail. Only the combos listed in `locked_bindings`
(`["XF86AudioMute", "XF86AudioRaiseVolume"]`) run. A locker that crashes
leaves the session locked; start another to unlock. See `src/protocols/lock.rs`.

Each seat has its own clipboard and primary selection (select, then
middle-click). Clipboard tools reach them without a window, through data
control (wlr and ext): `wl-paste --watch cliphist store` keeps the first
seat's history; `--seat seat1` picks another.

Idle daemons (swayidle) get each seat's idle time (`ext-idle-notify`):
input on an agent's seat doesn't keep yours awake. An app that asks to
stay awake (`idle-inhibit`: mpv playing, a video call) keeps the seats on
its workspace awake while a screen shows its window. swayidle's
`before-sleep` comes from logind, and the session lock does the locking.

An app can bring a window forward (`xdg-activation`: a link clicked in a
terminal raises the browser) for the seat whose input asked: that seat goes
to the window and focuses it; other seats don't move. Without recent input
behind it, the request does nothing. What a seat spawns gets a token
(`XDG_ACTIVATION_TOKEN`), so relaunching a running app brings it back.

Each seat on the shown workspace has its pointer drawn with a real cursor:
the app's (its own surface, or a shape it names), else the theme's arrow,
from `XCURSOR_THEME` and `XCURSOR_SIZE`. Seat 0 has the theme as it is;
the others have it tinted their color. The window a seat focuses has a
border in that color. Clicking
focuses without scrolling. Seats start on workspaces of their own (seat0 on
1, seat1 on 2, …), and each screen shows one seat's.

## Run on a VT (DRM/libinput)

The direct backend uses libseat for device access, udev for GPU and monitor
hotplug, libinput for devices, and a damage-tracked DRM compositor per output.
Winit remains the default, so existing nested runs and headless tests keep
using it.

Build dependencies on Arch include `libinput`, `seatd` (libseat), `libdisplay-info`,
`libdrm`, `mesa`, `libglvnd`, `systemd-libs` and `pkgconf`. From an active VT
login with a logind session (or a configured seatd):

```sh
wm --backend drm -c foot
```

Devices use seat 0 unless their exact libinput name is in the config file's
`devices` (`{"USB Keyboard":1,"USB Mouse":1}`). Names and assigned seats are
logged when devices connect; seat indices start at zero and must be below
the number of seats. On DRM, Ctrl+Alt+F1 through F12 switch VTs.
Session pause and device removal release held input, and returning to the VT
restores scanout. Clients can hand over GPU buffers through linux-dmabuf (as Mesa's EGL does) as
well as `wl_shm`.

Bars, launchers and backgrounds (Quickshell, fuzzel) use the layer shell.
Room a bar keeps for itself is taken off its screen's workspaces; `wm msg
tree` shows each screen's `area` and `layers`. A launcher that wants the
keyboard gets the keyboard of the seat that started it (`layer_focus` in
the tree), and gives it back to that seat's window when it closes.

With `RUST_LOG=wm=trace`, frame submissions are logged as `DRM frame
queued`. A live mode change keeps the screen number. wm is made for one GPU
driving every screen; rendering across two GPUs isn't supported.

## Control socket

The socket is `$XDG_RUNTIME_DIR/wm.<wayland socket>.sock`. Everything
started inside wm gets its path in `$WM_SOCK`; `wm msg` talks to it and
prints one JSON line (`{"ok":true,"result":…}` or `{"ok":false,"error":…}`).

```sh
wm msg tree                    # windows, workspaces, seats
wm msg focus right
wm msg seat 1 click 300 200    # any seat; without `seat N`, the one the host drives
wm msg seat 1 screenshot a.png # what seat 1 sees, as a PNG, on screen or not
wm msg animations off
wm msg screen-new              # a virtual screen; screen-remove N / screen-add N unplug and replug
wm msg subscribe               # stays open: the state, then a line per change
wm msg help                    # the rest
```

Any seat can be driven through `wm msg` as hands would (a script, a
binding, a test, an agent with a seat of its own): `seat 1 type Hello, world!` (in the seat's layout; what it
can't type is refused up front), `seat 1 key ctrl+shift+t`,
`seat 1 click right 300 200`, `double-click`, `scroll 0 3 X Y` (notches),
`drag X1 Y1 X2 Y2` (paced, replies when done) and `focus-window ID`.
Bindings, menus and focus following the mouse behave as for anyone.

Other programs capture through `ext-image-copy-capture`: a screen as it
shows (`grim -o NAME`), or a window alone, wherever it is and whether or
not anyone sees it (`grim -T ID`, with its id from `wm msg tree`).
xdg-desktop-portal-wlr uses it too; recorders that don't speak it yet
(wf-recorder) get `wlr-screencopy`.

## In Misu

Misu installs it from `modules/wm/` in the parent checkout, which supplies
the session, Misu's bindings and startup commands (`modules/wm/config.json`);
see the parent `AGENTS.md`.
