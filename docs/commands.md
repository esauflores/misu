# Commands

The `wm` module links every executable in `modules/wm/bin/` (the desktop)
and `modules/wm/ai/` (the agents) into `~/.local/bin`. Each script's header
comment is its usage; run a script with no arguments or a wrong one to see
it.

## Desktop commands (`modules/wm/bin/`)

| Command | Does | Called by |
|---|---|---|
| `misu-session` | sets the environment, logs to the journal, loops `misu-wm-config` + `wm --backend drm` | greetd (`/usr/share/wayland-sessions/misu.desktop`) |
| `misu-wm-config` | merges `~/.config/wm/config.json`, `wm-colors.json` and the capture mode into `~/.local/state/rice/wm-config.json`; prints the path | `misu-session`, Super+Ctrl+Shift+R, `misu-wall`, `misu-bar-mode` |
| `misu-wall set IMG\|pick\|random\|restore\|current` | sets the wallpaper (swaybg) and the matugen palette, then reloads wm | wm startup (`restore`), the bar's wallpaper card, `theme` install |
| `misu-bar-mode visible\|invisible\|toggle\|status` | shows or hides the bar and popups in screenshots, shares and recordings (default: invisible) | the bar's settings card, Super+Shift+H |
| `misu-lock` | locks with the bar's lock screen and waits until it is up; else swaylock | Super+L, the session card, swayidle `before-sleep` |
| `misu-shot region\|output` | screenshot to `~/Pictures/Screenshots` and the clipboard; `output` is seat 0's screen | Super+Shift+S, Print |
| `misu-record start\|stop\|toggle\|status\|area\|audio` | records with wf-recorder to `~/Videos/Recordings` | the bar's record card, Super+Shift+R |
| `misu-keyboard-reset` (`modules/wm/`, installed to `/usr/local/bin`) | starts the built-in keyboard's driver again (`rescan` on the i8042 KBD port), as root through pkexec with no password (polkit action `org.misu.keyboard-reset`, active session only) | the session card's "Reset keyboard" |
| `misu-share-pick` | the portal's screen-share chooser: sources on stdin, the choice on stdout | xdg-desktop-portal-wlr (`xdpw.conf`) |

### Details

- **Invisible mode** adds the layers `misu`, `misu-edge`,
  `misu-notifications` and `misu-osd` to wm's `uncaptured_layers`. They show
  on screen but not in captures. PrtSc and recordings then take only the
  windows' part of the screen.
- **misu-record** keeps its settings in `~/.local/state/rice/record-area`
  (`screen` or `region`) and `record-audio` (`none`, `mic`, `computer`). A
  recording's pid, file and start time are in `$XDG_RUNTIME_DIR/misu-record`.
- **misu-share-pick** writes the sources and their thumbnails to a
  temporary folder in `$XDG_RUNTIME_DIR`; the bar's share card answers on a
  FIFO. fuzzel is the fallback when no bar shows (no bar, or a full-screen
  window). No answer declines the share.
- **misu-wall** reads `~/Pictures/Wallpapers` (`RICE_WALLPAPERS` overrides
  it). Without a display (the installer), it writes only the palette.

## Agent commands (`modules/wm/ai/`)

`misu-ai-seat`, `misu-ai-browser`, `misu-ai-browser-headless`,
`misu-ai-editor`, `misu-ai-metrics`. See [seats.md](seats.md) and each
tool's skill in `modules/wm/skills/`.

## wm and the bar

- `wm msg help` lists the compositor's commands; `wm/README.md` explains
  them.
- `qs -c misu ipc call menu toggle <card>` opens a bar card;
  `modules/bar/README.md` lists the targets.
