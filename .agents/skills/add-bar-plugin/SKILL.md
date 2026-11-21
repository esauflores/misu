---
name: add-bar-plugin
description: Add a widget to the Misu Quickshell bar (a rail button and optional slide-out card). Use when adding a new indicator, control, or card to the bar in modules/bar.
---

# Add a bar plugin

Plugins live in `modules/bar/plugins/<kind>/`, one folder each. Read
`modules/bar/README.md` first, and an existing plugin of similar shape
(`battery` for a button + card + service, `quicksettings` for a button only).

## Files

- `Rail.qml`: the rail button, a `RailItem` (`import "../../rail"`) with
  `card: "<kind>"` and an `icon`; it opens the card on a click. A button that
  does more handles `onClicked` and opens its card with `openCard("<kind>")`;
  a button of its own makes the root a `RailSlot` (`edge`, `s`, `widgetId`,
  `menuRequested`).
- `Popout.qml` (optional): the card, a `PopoutBody` (`import "../../popouts"`),
  which has `s` (scale), `open`, `maxHeight`, `wantsKeyboard` and
  `requestClose()`; built from the shared pieces in `modules/bar/popouts/`.
  Tall content scrolls on its own (FrameSurface caps cards at
  `Config.cardMaxHeight`).
- A service singleton (optional), e.g. `Foo.qml` with `pragma Singleton`,
  polling a CLI through `Quickshell.Io.Process` or a D-Bus API. Backends stay
  with their plugin; its own files and other plugins use it through
  `import qs.plugins.foo`.

## Wiring

1. Register it in `modules/bar/plugins/index.js`:
   `"<kind>": { rail: ["<rail-id>"], popout: { minWidth: 280 } }`
   (omit `popout` for a button only; `keyboard: "ondemand"` if the card has a
   text field).
2. In `modules/bar/frame/FrameSurface.qml`, next to the others, add
   `import "../plugins/<kind>" as Plugin<Kind>`, and if it has a card,
   `Component { id: <kind>Body; Plugin<Kind>.Popout {} }` and
   `<kind>: <kind>Body` in `bodies`.
3. Place the rail id in a zone: the default in `modules/bar/services/Config.qml`
   (`defaultRail`), or per user in `~/.config/misu/config.json`.
4. Packages the plugin needs at runtime go in `modules/bar/packages.txt`
   (see the `add-module` skill). Mention new binaries in the README's runtime
   dependencies and the plugin list.
5. Run `modules/bar/qmlls-build` (with the bar running) so Zed's QML server
   knows the new files.

## Style

Colors from `Theme`, sizes from `Config`/`s`, icons via
`MaterialIcon { name: "<material symbol>" }`, motion from `Motion`. Match the
comment style of neighboring files: a short header comment saying what the
file draws or serves.

## Check

`test/bar-check.py` runs a copy of the bar headless (under wm in a headless
cage, on its own D-Bus session; the running bar is left alone) and checks it
loads with a clean log, the workspace dots, that every card in `index.js`
builds and fits, and that notification popups expire. Then Haiku (`claude
-p`, pinned like the browser eval's) reviews each card's screenshot for what
numbers miss: clipped or overlapping text, icons shown as their names, rows
out of line (about $0.01 a run; `--no-review` skips it). Run it after every
change; a new card is checked by being in `index.js`. `qs -c misu ipc call
inspect state` gives the same numbers for the running bar.

The bar config is linked, so the running bar picks up edits after a reload:
`qs kill -c misu; qs -c misu` in the session, or in the VM over SSH (see the
`test-in-vm` skill). Open the card with
`qs -c misu ipc call menu toggle <kind>` and screenshot with `grim`.

Compositor state comes from `services/Wm.qml` (`wm msg subscribe`). Target seat
0 for the user's workspace controls. Agent-seat cursors are drawn by wm.
