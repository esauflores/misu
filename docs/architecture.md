# Architecture

Misu is an Arch Linux desktop built from one checkout at `/opt/misu`. The
installer links user config from the checkout into `$HOME`. So an edit under
`modules/` is live at once; a reload or a restart applies it.

## Start-up chain

```
firmware ─► Limine (boot) ─► kernel + initramfs (resume hook)
        ─► greetd ─► cage ─► qs -p /etc/greetd/misu/shell.qml   (greeter)
        ─► misu-session  (modules/wm/bin, run from the checkout)
              ├─ exports the Wayland, Qt, GTK and cursor environment
              ├─ sends its output to the journal (tag misu-session)
              ├─ misu-wm-config ─► ~/.local/state/rice/wm-config.json
              └─ wm --backend drm --config <that file> --session <file> [--restore]
                    └─ "startup" in modules/wm/config.json:
                         dbus-update-activation-environment (WM_SOCK, WAYLAND_DISPLAY, DISPLAY, …)
                         misu-wall restore     (swaybg + matugen palette)
                         qs -c misu            (the bar)
                         polkit-mate agent
                         wl-paste --watch cliphist store
                         swayidle -w before-sleep misu-lock
```

- `misu-session` loops. wm exit 75 (`wm msg restart`) or a crash starts wm
  again. Exit 0, 129, 130 or 143 ends the session. Three crashes in 60
  seconds also end it, and greetd shows the greeter.
- The second and later starts add `--restore`. wm then opens the apps from
  `wm-session.json` again in their places.

## Config and palette flow

```
wallpaper ──misu-wall──► matugen ──► ~/.local/state/rice/*-colors, *.theme, *.yaml
                                          │
modules/wm/config.json ─┐                 │ wm-colors.json
bar-mode (invisible?) ──┴─► misu-wm-config ┴─► wm-config.json ─► wm (reload)
                                          │ misu-colors.json ─► bar (live)
                                          │ foot-colors.ini  ─► foot (include)
                                          │ fuzzel, btop, zed, hermes ─► links in ~/.config
```

- The checkout holds the templates (`modules/theme/matugen/templates/`).
  matugen writes the results to `~/.local/state/rice/`. The checkout never
  holds generated files.
- `misu-wm-config` merges three inputs: the tracked `config.json`, the
  palette's `wm-colors.json`, and the capture mode from `misu-bar-mode`.
- See [modules/theme.md](modules/theme.md) for each template's reader.

## The parts

| Part | Code | Talks to |
|---|---|---|
| Compositor | `wm/` (Rust, smithay) | apps over Wayland; everything else over its socket `$WM_SOCK` (`wm msg`) |
| Bar | `modules/bar/` (Quickshell, QML) | wm through `wm msg subscribe`; D-Bus services; `misu-*` commands |
| Greeter | `modules/greeter/shell.qml` | greetd's IPC; starts `misu-session` |
| Commands | `modules/wm/bin/` | wm, the bar (`qs -c misu ipc call …`), matugen |
| Agent tools | `modules/wm/ai/` | wm's seats, Brave over DevTools, Zed, Obscura |
| Palette | `modules/theme/matugen/` | matugen writes; wm, bar, foot, fuzzel, btop, Zed, Hermes read |

## Two control channels

- **wm's socket.** `$XDG_RUNTIME_DIR/wm.<wayland socket>.sock`, path in
  `$WM_SOCK`. One text line in, one JSON line out. `wm msg help` lists the
  commands. Bindings use the same grammar.
- **The bar's IPC.** `qs -c misu ipc call <target> <function> [args]`.
  Targets: `menu` (open or close a card), `bar`, `osd`, `lock`, `updates`.
  See `modules/bar/README.md`.

## Seats

wm has six seats. Seat 0 is the user. Seats 1 to 5 are for agents. Each seat
has its own pointer, keyboard focus, workspace and clipboard. See
[seats.md](seats.md).
