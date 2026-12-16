# Glossary

**Agent seat.** Seats 1 to 5. Each stays on its own workspace. See
[seats.md](seats.md).

**AI workspace.** Seat 1's workspace, number 0. Super+0 opens it.

**Bar.** The Quickshell shell in `modules/bar`, config name `misu`. It
includes the rail, the cards, notifications, the OSD and the lock screen.

**Card** (also *popout*). The panel that slides out of the rail for one
plugin (`plugins/<kind>/Popout.qml`).

**Carrier.** An agent seat whose pointer and keyboard wm uses to carry the
user's input into a one-seat app (Zed) that took the agent's seat.

**Checkout.** The Git working tree at `/opt/misu`. Config links point into
it.

**Invisible mode.** The default capture mode: the bar and its popups show
on screen but not in screenshots, shares and recordings
(`misu-bar-mode`).

**Killswitch.** The On/Off switch in the bar's agent card. Off pauses every
agent seat. Only a real click flips it.

**Module.** A folder in `modules/` with `packages.txt`, `install.sh` and
`uninstall.sh`. See [modules/](modules/).

**Palette.** The colors that matugen makes from the wallpaper, written to
`~/.local/state/rice/`.

**Plugin.** One bar feature in `modules/bar/plugins/<kind>/`: a rail button
(`Rail.qml`), a card (`Popout.qml`), and its service.

**Rail.** The bar's strip on the right edge of the screen.

**Rice.** A customized Linux desktop. Misu is one.

**Seat.** An independent user of wm, with its own pointer, focus,
workspace, clipboard and color. Seat 0 is the user.

**Session file.** `~/.local/state/rice/wm-session.json`: the apps with
windows, for `--restore` after a restart.

**Task agent.** A clean pi agent (`pi --mode json`, on `misu/work` by
default) that a `misu-ai-* task "TASK"` command starts for a whole task.

**Uncaptured layers.** Layer surfaces (by namespace) that wm leaves out of
captures; wm's `uncaptured_layers` option.

**wm.** Misu's scrolling Wayland compositor in `wm/` (Rust, smithay).
