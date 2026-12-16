# misu

A Quickshell bar for wm: a single ink rail on the right edge, a card that
slides out of the rail for each widget, and misu's own notification popups.

```sh
qs -c misu          # or: quickshell -p path/to/misu
```

## Layout

```
shell.qml              entry: a Frame per screen, notification and OSD popups, IPC handlers
MaterialIcon.qml       the only icon primitive (Material Symbols)
BrandMark.qml          the black hole seal (config.json markText / markImage)
frame/                 one monitor's bar
  Frame.qml            exclusive zone (FrameEdge) + overlay (chrome, rail, cards)
  FrameEdge.qml        reserves the rail's width so tiled windows stay clear
  FrameChrome.qml/.js  the painted band around the screen hole
  CardManager.qml      which card is open; input mask; one FrameSurface per plugin
  FrameSurface.qml     loads plugins/<kind>/Popout.qml into the shared Popout
rail/                  the strip: layout, widget host, button, plugin button (RailItem), tray, workspaces
plugins/<kind>/        one feature per folder: Rail.qml (rail button), Popout.qml (card)
                       and the service for its backend (notifications also: Popups.qml)
plugins/index.js       plugin registry: rail ids → kinds, card widths, keyboard mode
popouts/               the card shell (Popout.qml) and pieces shared by several cards
services/              shell-wide singletons: Theme, Config, Motion, Wm,
                        ShellState and Feedback (OSD state)
plugins/osd/           passive Ito-style volume, brightness and microphone display
```

The default rail groups related cards behind one button each, with a shared
`popouts/PopoutGroup.qml` (tabs, or cards stacked with a hairline between):
`ai` (the robot, or a usage glyph with
one seat; its card stacks AI usage over the agent) and the brand mark's card
(`quicksettings`: settings over session). `mpris` always shows; `record` only
while recording. Every grouped card still opens alone
over IPC, and its own rail id still works in `rail` config.

Plugins: `audio`, `battery`, `bluetooth`, `calendar` (the clock), `notifications` (the bell under it),
`aiusage` (Claude and Codex usage via the `ai-usagebar` CLI, a tab each),
`updates` (the number of pending repo and AUR updates, from `checkupdates` and `paru -Qua` every three hours; hidden at zero; a click runs `paru` in foot; no card),
`agent` (seat 1 as a robot in the rail's middle, after record: it pulses while the agent works and opens a card with the On/Off switch, what the agent is doing and a row to its workspace; wm takes the switch only from the bar right after a real click, never as a command; hidden with one seat),
`mpris`, `network`,
`record` (screen recording over `wm`'s `misu-record`; a rail button and Super+Shift+R open it, a red dot while recording stops it),
`settings` (invisible mode: whether the bar and the notification and volume popups show in screenshots, shares and recordings, over `misu-bar-mode`; under the brand mark),
`launcher` (app search over the desktop entries; no rail button, Super+Space opens it),
`clipboard` (cliphist history with image thumbnails; no rail button, Super+Shift+V opens it),
`wallpaper` (a grid of `~/Pictures/Wallpapers` over `wm`'s `misu-wall`; no rail button, Super+Shift+Q opens it),
`keys` (the wm key bindings, searchable, Enter runs one; no rail button, Super+K opens it),
`session` (lock, suspend (`suspend-then-hibernate`, else plain suspend), log out, restart, power off, reset keyboard (`misu-keyboard-reset`); no rail button, Super+Esc opens it),
`share` (what to share on a screen share, over `wm`'s `misu-share-pick`; no rail button, the portal opens it). Built-in rail widgets:
`quick-settings` (the Misu mark), `workspaces` (5 fixed dots plus any
extra workspaces) and `tray`.

Each backend lives with the plugin that owns it. Other modules import it by
folder, e.g. `import "../network"`:

| plugin | service |
|---|---|
| audio | `Audio` (PipeWire) |
| battery | `Battery` (UPower), Quickshell's `PowerProfiles` |
| bluetooth | `BtLink` (BlueZ, bluetoothctl) |
| calendar | `TimeFormat` |
| network | `Network` (nmcli) |
| notifications | `Notifs` (notification server; also feeds the popups) |

Icons are Material Symbols ligature names (`"volume_up"`). Each module picks
its own names inline through `MaterialIcon { name: ...; size: ... }`.

## IPC

```sh
qs -c misu ipc call menu toggle audio       # any card: audio network bluetooth
                                            #   battery calendar notifications mpris aiusage
                                            #   launcher clipboard wallpaper keys session
                                            #   record settings agent ai
                                            #   quicksettings
qs -c misu ipc call bar toggle              # hide/reveal the rail
qs -c misu ipc call osd brightness          # refresh brightness OSD after brightnessctl
qs -c misu ipc call updates refresh         # count pending updates again
```

## Config

Optional `~/.config/misu/config.json` (live-reloaded). Every key has a default:

| key | default | |
|---|---|---|
| `rail.size` | `48` | rail width (px) |
| `rail.reveal` | `true` | `false` hides the rail until hover |
| `rail.top` | `["quick-settings","workspaces"]` | widget ids per zone |
| `rail.center` | `["clock","notifications","ai","mpris","record","updates"]` | |
| `rail.bottom` | `["tray","audio-output","bluetooth","network","battery"]` | other ids: `audio-input`, `ai-usage`, `agent`, `settings` |
| `fontScale` | `1.0` | clamped 0.7–1.6; multiplied by Theme.cardScale (1.0) |
| `fontFamily` | `"Space Grotesk"` | |
| `frameThickness` / `frameCorner` / `frameOpacity` | `2` / `8` / `1` | |
| `markText` / `markImage` | `""` / `""` | a glyph or an image path in place of the drawn mark |
| `clock24h` | `true` | |
| `reduceMotion` | `false` | |
| `cardMaxHeight` | `0.7` | tallest a card grows, as a fraction of the screen (0.3–0.95); taller content scrolls |

`rail` merges key by key over the default, so `{"rail":{"size":44}}` keeps the zones.

## Colors

`Theme` has a built-in palette and watches
`$XDG_STATE_HOME/rice/misu-colors.json` (default `~/.local/state/rice/`).
To generate that file, use the matugen template in the rice repo, `modules/theme/matugen/templates/misu-colors.json`
(it uses `{{colors.<role>.default.hex}}`) with that output path.
Rewriting the file recolors Misu live.

## Runtime dependencies

Binaries: `wm` (`services/Wm.qml` follows `wm msg subscribe`), `nmcli`, `pactl`, `bluetoothctl`,
`brightnessctl`, `sh`, `jq`, `xdg-open`, `checkupdates` (pacman-contrib), `paru`, `foot`, and `ai-usagebar` (AUR `ai-usagebar-bin`; the AI usage
card runs `ai-usagebar usage --json` every five minutes and when opened. Claude
and Codex work from their CLIs' logins; other providers go in
`~/.config/ai-usagebar/config.toml`).

Services over D-Bus: PipeWire, UPower, BlueZ, NetworkManager, power-profiles-daemon.

Fonts: Space Grotesk, Material Symbols Rounded (icon glyphs), Noto Sans,
Noto Sans CJK JP.

Quickshell must be built with Qt Multimedia Effects (`QtQuick.Effects`);
Qt5Compat is not needed.

Misu is the notification daemon, so don't run mako or dunst next to it.
The wallpaper is not misu's job; use swaybg.

## Testing

The former Nix container smoke test was removed with the Nix configuration.
Run Misu from a Quickshell session with `qs -c misu`.

The bar follows `wm msg subscribe` and switches workspaces for seat 0.
wm draws each seat's cursor; no pointer overlay or helper card is needed.
