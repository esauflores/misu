# Module: bar

## Purpose

The Quickshell bar, config name `misu`. It has:

- a rail on the right edge;
- a card that slides out for each widget;
- the notifications, the OSD and the lock screen.

The bar itself: `modules/bar/README.md` (layout, plugins, IPC, config keys,
colors, runtime dependencies). To add a widget, use the `add-bar-plugin`
skill.

## Packages

`ai-usagebar-bin`, `ttf-material-symbols-variable`, `otf-space-grotesk`,
`qt6-imageformats`.

## Installs

| Source | Target | How |
|---|---|---|
| `modules/bar/` | `~/.config/quickshell/misu` | link |
| — | `modules/bar/.qmlls.ini` (git-ignored) | touched |
| `modules/bar/qmlls-build` | `modules/bar/.qmlls-build/` (git-ignored) | run when `.qmlls.ini` has `buildDir=` |

## Services

None. wm's `startup` runs `qs -c misu`.

## Uninstall

Removes the link, `.qmlls-build` and `.qmlls.ini`. With `--packages`,
removes the packages.

## Notes

- **wm link.** `services/Wm.qml` follows `wm msg subscribe`. Workspace
  actions target seat 0.
- **Rail groups.** `popouts/PopoutGroup.qml` puts related cards behind one
  button: `ai` (AI usage over the agent card), and the brand mark (settings
  over session). The clock opens the calendar; the bell under it opens the
  notifications. Media always shows; record shows only while it records.
  A tray item's menu opens as a card (`plugins/traymenu`).
- **Agent card and killswitch** (`plugins/agent`, under the robot of
  `plugins/ai`). The robot pulses while an agent seat works. While the
  switch is off, wm refuses every agent seat's commands. Only the bar can
  flip it: wm takes `pause` only from the bar's process, right after a
  pointer device clicked it, never from a command. See
  [seats.md](../seats.md).
- **Updates** (`plugins/updates`): the number of pending updates from
  `checkupdates` and `paru -Qua`, every 3 hours; hidden at zero. A click
  opens foot, which runs `paru` and waits for Enter.
  `qs -c misu ipc call updates refresh` counts again. The AUR count includes
  the packages the 7-day cooldown holds back (base module), so a run can stop
  with them named.
- **Power modes** (the battery card): Quickshell's `PowerProfiles`
  (power-profiles-daemon over D-Bus); Performance shows only where the
  hardware has it.
- **AI usage** (`plugins/aiusage`): polls `ai-usagebar usage --json` every
  five minutes and when it opens.
- **Share** (`plugins/share`): the portal's chooser card for
  `misu-share-pick`; fuzzel is the fallback.
- **Qt language server.** Quickshell fills `.qmlls.ini` with this machine's
  import paths while the bar runs. `qmlls-build` turns it into
  `.qmlls-build` for `.zed/settings.json`.
- After a bar change, run `test/bar-check.py` (see
  [testing.md](../testing.md)).
- The bar is the notification daemon: do not run mako or dunst with it.
