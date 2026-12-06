# Agent notes

Misu is an Arch Linux rice: the wm compositor, a Quickshell bar and a matugen
palette. The checkout lives at `/opt/misu`: `install.sh` refuses to run from
elsewhere (`--dry-run` only warns). `install.sh` links config from the
checkout into `$HOME`, so edits under `modules/` are live wherever it is
installed.

## Conversation cues

Treat these phrases as intent signals, not as medical indicators:

- `wait`: stop tool use and implementation. Summarize the current state and discuss.
- `mmh`, `hmm`, or `what about`: discuss options. Do not change files yet.
- `I think`: treat the statement as tentative, not as approval.
- `ok`, `yep`, `agree`, or `add it`: approve the last clear proposal.
- `nah` or `no`: reject the last proposal and continue the discussion.
- `research first`: research and report before making changes. Use
  `misu-ai-browser-headless task` for public pages without sign-in. Use
  `misu-ai-browser task` when sign-in or the user's visible browser is needed.
  Give the task a URL, goal, finish condition, and report format.

When a phrase conflicts with an explicit request, follow the explicit request.
Ask when the intended action remains unclear.

## Layout

Everything installed belongs to a module in `modules/<name>/`. A module has:

- `packages.txt`;
- `install.sh`: installs those packages, links its user config, copies its
  root-owned files to `/etc`, `/usr/share` and `/opt`, and enables its
  services;
- `uninstall.sh`: undoes it.

The top-level `install.sh` sources the module scripts. It holds the helpers
(`run`, `as_user`, `link`, `unlink_ours`, `install_packages`,
`remove_packages`), bootstraps yay and runs the modules in order. A module
script run directly delegates to it.

```sh
sudo ./install.sh                        # every module
sudo ./install.sh bar theme              # just these
sudo modules/bar/install.sh              # same as ./install.sh bar
sudo ./uninstall.sh [--packages] [mod]   # --packages also removes their packages
./install.sh --dry-run [mod]             # prints every operation, no root needed
```

- `base`: build tools, yay, jq, network, Bluetooth, power, PipeWire,
  Quickshell, fonts, XDG user folders (`xdg-user-dirs`), Wi-Fi's regulatory
  database, zram swap, a ufw firewall (incoming denied, except from
  `tailscale0`), fwupd, paccache's and reflector's timers, man pages, and
  archive, transfer, drive and hardware tools. Its uninstall keeps
  everything.
- `intel`: Intel graphics drivers (mesa, Vulkan, VA-API), microcode and
  firmware, Intel's only (archinstall's every-vendor `linux-firmware` is
  removed). A udev rule keeps the i915 GPU at 300 MHz or more while it works:
  at its 100 MHz floor, 2% of frames missed under load.
- `boot`: Limine as the boot loader.
  - It boots straight in. A key press in the first second shows the menu.
  - `limine-mkinitcpio-hook` and `limine-snapper-sync` make the entries: one
    per kernel (each with a fallback initramfs) and one per btrfs snapshot.
    They are the fallbacks, because the old loader's kernels on the ESP get
    no more updates.
  - Misu owns only the globals at the top of `limine.conf`.
  - Snapper's `root` config is written directly, around archinstall's
    `@.snapshots`: snap-pac snapshots only, the newest 30 kept plus 10
    important ones (`boot/snap-pac.ini` marks kernel, firmware, microcode,
    mesa, systemd and Limine updates).
- `greeter`: a Quickshell login screen (username and password) under Cage on
  greetd. It uses `bar`'s Space Grotesk font and `theme`'s wallpaper, and
  starts `modules/wm/bin/misu-session` straight from the checkout.
- `wm`: the compositor and the session.
  - It builds the Rust compositor in `wm/` with cargo, installs it at
    `/usr/local/bin/wm`, and links `modules/wm/config.json` into
    `~/.config/wm/`. fuzzel, the session entry and the `misu-*` commands
    live here too.
  - The Misu session runs `wm --backend drm`, realtime through rtkit (under
    agents' load, a normal thread missed 1% of frames; realtime, 0.4%).
  - Startup exports `WM_SOCK`, `WAYLAND_DISPLAY` and `DISPLAY` to
    D-Bus/systemd, restores the wallpaper, and starts the bar, polkit,
    cliphist and swayidle (lock before sleep).
  - `misu-wm-config` merges the tracked config with matugen's
    `wm-colors.json` into `~/.local/state/rice/wm-config.json`. The session
    reads that file. Super+Ctrl+Shift+R makes it again and reloads wm.
  - Super+Ctrl+Shift+Q (`wm msg restart`, exit 75) makes `misu-session`
    start wm again, a new build included, without the greeter. A crash does
    the same; three crashes in a minute go back to the greeter.
  - Apps close with wm. wm (`--session`) keeps the apps with windows in
    `~/.local/state/rice/wm-session.json` and opens them again in their
    places after the restart (`--restore`).
  - The portal is the upstream `xdg-desktop-portal-wlr-git` package: extra's
    0.8.4 build misses the fix for the first capture frames. xdg-foreign puts
    a portal's dialog over the window that asked for it.
  - The `misu-ai-*` tools for agents are in `ai/`; see "Agent tools" below.
- `bar`: the Quickshell bar (config name `misu`).
  - `services/Wm.qml` follows `wm msg subscribe`. Workspace actions target
    seat 0.
  - The rail groups related cards behind one button
    (`popouts/PopoutGroup.qml`): `ai`, and the brand mark (settings over
    session). The clock opens the calendar, and the bell under it the
    notifications. Media always shows; record shows only while recording.
    A tray item's menu opens as a card (`plugins/traymenu`).
  - `plugins/agent` is the agent seat's card, under the rail's robot
    (`plugins/ai`, which pulses while any agent seat works; its card is
    stacked under AI usage). It has the killswitch: while it is off, wm
    refuses every agent seat's commands, and `misu-ai-browser` checks it
    through `wm msg seat 1 busy`.
    Only the bar can flip it: wm takes `pause` only from the bar's process,
    right after a hand clicked it, never from a command (an agent's socket
    clicks don't count).
  - `plugins/aiusage` polls the `ai-usagebar` CLI for Claude and Codex usage.
  - `plugins/share` asks what to share for `wm`'s `misu-share-pick`, the
    portal's chooser (`wm/xdpw.conf`), with fuzzel as a fallback.
- `theme`: matugen config and templates, wallpapers, GTK/Qt/cursor settings.
- `shell`: zsh, foot, starship.
- `apps`:
  - herdr, mimeapps, Iotas, QGIS, Tailscale, and `test/vm.sh`'s QEMU.
  - Hermes Agent: the persistent coordinator for research, memory, schedules,
    provider routing and delegation. Its `SOUL.md` is `apps/agents/AGENTS.md`
    (the rules Claude Code and Codex read), and it reads `~/.agents/skills`.
    matugen writes its skin `misu`. Its data stays in `~/.hermes/`.
  - Obscura, the headless browser for `misu-ai-browser-headless`.
  - Brave Origin, the only browser: 0.9 scale, policies in
    `/etc/brave/policies/managed` (no password manager, forced extensions).
  - Zed (it replaced VS Code): on Wayland, 0.9 font sizes, defaults merged
    into its settings, matugen theme `Misu`.
  - Loupe and mpv: image, video and audio defaults; mpv keeps the last frame.
  - AI CLIs: Codex unrestricted, like Claude Code. `apps/agents/AGENTS.md` is
    linked as their global rules (`~/.claude/CLAUDE.md` and
    `~/.codex/AGENTS.md`): answers in ASD-STE100 Simplified Technical
    English, about 80%.
  - The Archify skill (diagrams and explainers). After each install,
    `apps/archify/skin` puts in Misu's look and a shorter `SKILL.md` (simple
    diagrams, no cards, explainers only when asked, text in ASD-STE100 at
    about 80%). `misu.css`: dark only; zoom and Export are the only controls.
    `misu.js`: diagrams at most 1.12 times their size, the node card beside
    its node, an ERD table's fields in it, the panel filling the window with
    the legend and zoom in its bottom corners; no Node index, no selecting.
    zshrc points `ARCHIFY_CHROME` at Brave for Archify's browser checks.
  - Workflow skills for Claude Code and Codex: use `misu-coding` for
    architecture, system design, stack choices, refactors, performance work,
    competing fixes, Python style and spikes. Other workflows include
    systematic-debugging, verification-before-completion, handoff, and
    writing-for-agents.
- `containers`: Docker and Compose. Docker starts on demand through its socket.
  The module adds the user to the `docker` group and uses `ufw-docker` to protect published ports.
- `games`: Steam from the multilib repository (the module enables it), with
  the Intel GPU's 32-bit OpenGL and Vulkan drivers, and GE-Proton
  (`proton-ge-custom-bin`). Steam runs through xwayland-satellite. The
  uninstall turns multilib off when no `lib32-` package is left.
- `android`: Waydroid (LineageOS 20, Android 13, Google Play image) in a
  container on the stock kernel's binder.
  - ARM apps run through Intel's libhoudini (`waydroid-extras` from
    `waydroid-script-git`, which supports only Android 11 and 13 images).
  - The clipboard is shared through `python-pyclip`. ufw rules let its
    `waydroid0` bridge through (DNS, DHCP, routing). A keyboard layout for
    Waydroid's virtual keyboard comes from the stock image (`keylayout.sh`).
  - The Play Store needs the device registered once
    (`sudo waydroid-extras certified`).
  - The uninstall keeps `/var/lib/waydroid` and Android's data.

When you add a package or an installed file, put it in its module's
`packages.txt` or `install.sh`, undo it in `uninstall.sh`, and check both with
`--dry-run`.

## Seats and agent tools

Seats are independent users (see `wm/README.md`). Seat 0 is the user. Seats
1 to 5 are agents' (`"seats": 6`), each confined to a workspace of its own,
which the bar doesn't number. The user can open seat 1's, the AI workspace,
with Super+0 or its bar dot. One killswitch pauses every agent seat.

- An app the user launched sees only seat 0's `wl_seat`. An app an agent seat
  launched sees that seat's and seat 0's. So the user can work in an agent's
  apps (QGIS, any Qt or GTK 4 app), but agents never in the user's.
- Apps that no seat launched (the ones D-Bus or systemd start, Nautilus
  included) count as seat 0's. But the desktop portal sees every seat, so the
  agent answers the file dialogs its own apps open. Its confinement to its
  own workspace keeps it out of the user's.
- A one-seat app that an agent launched takes the user's seat if it keeps the
  first (Brave, Electron): then the agent can't drive it. It takes the
  agent's seat if it keeps the last (Zed): then wm carries the user's input
  to it through the agent's seat, so the user can still work in it.
- An agent's app that asks for full screen gets it in its own tile (Brave
  then hides its tabs and toolbar); it never covers a screen.
- There is no virtual-output workspace, uinput device or separate pointer
  overlay.

The `misu-ai-*` tools are in `modules/wm/ai/`. Their skills (`skills/`) are
linked into `~/.agents/skills` (Codex and Hermes read it) and
`~/.claude/skills`.

- `misu-ai-seat` drives seat `MISU_AI_SEAT` (else 1; never 0): `open <command>`, `list`, `focus`, pointer
  and keys, `view` (the focused window as text from the apps' accessibility
  tree, with points to click, in place of screenshots), `shot`, `workspace`.
  Anything else goes to `wm msg seat N`. Its `task` claims a free agent seat
  (a lock in `$XDG_RUNTIME_DIR/misu-ai-seat/`), so several tasks run at once;
  the seat eval runs one per seat.
- `misu-ai-browser` runs a seat's own Brave profile, driven over DevTools.
- `misu-ai-editor` runs a separate Zed instance for each agent seat
  (`~/.cache/misu-agent-zed-N`), with the user's settings, themes,
  extensions and trusted projects linked or copied in. Its `task` claims a
  free seat with the same locks, so editor tasks also run at once.
- `misu-ai-browser-headless` is the headless counterpart in Obscura (no
  window, no pointer on a seat), in code mode after Cloudflare's. The agent
  writes one script for each step, against a typed page API: its one tool is
  the MCP `run_script` (`do 'SCRIPT'` from a shell). The script runs in
  `node --permission`, and the agent reads back only its logs and what
  changed. A daemon holds a page for each agent. It shims what the engine
  lacks: dialogs, drag and drop, pointermove, named form fields, Files over
  postMessage.
- `misu-ai-metrics [section…]` prints how Misu is doing, as JSON, at any
  moment: frame pacing over the last minute (`wm msg stats peek`, which
  starts nothing over); wm's, the bar's and the system's CPU, memory,
  temperature, battery and power draw; the GPU; top processes; session
  errors. Agents check it before and after a change.
- `task "TASK"` (in `misu-ai-seat`, `misu-ai-browser`,
  `misu-ai-browser-headless` and `misu-ai-editor`) hands a whole task to its
  own clean agent: `claude -p` on Haiku, or `codex exec` with
  `--model luna`, with the same prompt.
  - Its system prompt is the skill's `task.md` plus the skill from its first
    heading on. It has Bash only for its own command (the editor's also has
    the file tools in the caller's folder), and no MCP, hooks or git status.
  - The browser's task opens the task's page first and closes its tabs
    after. The editor's task gets what Zed shows before it starts, and the
    seat's task gets the windows on its workspace and the focused window's
    view.
  - Each skill's description tells callers, Claude Code and Codex alike, to
    use the task agent first.
- Design work in Canva and Figma was tried and removed (2026-12-02; its files
  are in `~/.local/share/misu-archive/`).

## Skills

`.agents/skills/` holds the workflows: `add-module`, `add-bar-plugin`,
`test-in-vm`, `browser-eval` (measures agents on web tasks with
`misu-ai-browser`; `--tool headless` for `misu-ai-browser-headless`, and
`headless-check.mjs` without a model), `editor-eval` (the same for their own
Zed with `misu-ai-editor`), `seat-eval` (GUI apps on their seat with
`misu-ai-seat`). `.claude/skills` links to it, because Claude Code reads only
that folder (Codex and Hermes read `.agents/skills` natively).

## Rules

- VM testing is optional. Before you test a change, ask the user whether they
  want it tested in the VM (see `test-in-vm`) or on the host, their laptop.
  On the host:
  - check with `--dry-run` first;
  - apply only what changed (the files, or the one step, e.g. installing one
    policy file), not a whole module;
  - get root through `pkexec` (sudo needs a terminal password).
- Never commit or push until the user has verified the change and asked for
  it, every time. Earlier permission does not carry over to the next change.
- Keep every `install.sh` idempotent: they run again after changes.
- Write the scripts for one version, installed from zero: the current
  checkout on a new Arch system. Each `uninstall.sh` undoes only what its
  `install.sh` does now. When something leaves Misu, remove its steps from
  both scripts; clean up the host by hand, once.
- After a bar change, run `test/bar-check.py`: scripted checks, headless,
  about two minutes; the running bar stays as it is. Optional: `--review`
  adds Haiku, which looks at each card's screenshot (about $0.01).
- Optional, after a wm or animation change: `test/fps-check.py` runs the
  animations in the live session (about two minutes, hands off). It fails a
  scenario that misses over 1% of its frames. `--workspace N` adds slides
  over your workspace N.

## Testing in the KVM VM (optional)

`test/vm.sh` boots an Arch VM under KVM with virtio-gpu GL (the Wayland
compositor needs it), in an SDL window with app id `rice-vm` at the host's
resolution.

- Full screen comes from the host compositor: give app id `rice-vm` a
  full-screen window rule (in niri: `window-rule { match app-id="^rice-vm$";
  open-fullscreen true; }`).
- Ctrl+Alt+G grabs the keyboard and pointer, so Super shortcuts reach the
  guest. Press it again to release them.
- The state lives in a VM folder, `~/.cache/rice-vm` by default
  (`RICE_VM_DIR` overrides it): `arch.qcow2` (40G), the UEFI vars, the ISO
  and `qmp.sock`.
- The host needs `qemu-desktop`, `edk2-ovmf` and `socat`, and a writable
  `/dev/kvm`.

```sh
test/vm.sh                     # boot the disk; first run downloads the ISO and boots it
test/vm.sh --iso               # boot the ISO again (reinstall or rescue)
test/vm.sh -display none       # extra args go to qemu; this runs it headless
RICE_VM_DIR=/tmp/x test/vm.sh  # throwaway VM
```

It blocks until the VM powers off. Start it detached, so the VM outlives an
agent session: `setsid -f test/vm.sh >/dev/null 2>&1 </dev/null`. A plain
background job dies with the session. For the same reason, run long jobs in
the guest as `systemd-run` units. To start over, delete `arch.qcow2` in the VM
folder.

### First install (the user does this in the window)

In the ISO, run `archinstall` with: the minimal profile, btrfs with
subvolumes, systemd-boot, NetworkManager, a regular user in `wheel` (any
name), the user's timezone, and the extra package `openssh`. After the
reboot, as that user, mount the host checkout at `/opt/misu` and install from
it:

```sh
sudo systemctl enable --now sshd
sudo mkdir -p /opt/misu
echo 'rice /opt/misu 9p trans=virtio,version=9p2000.L,nofail 0 0' | sudo tee -a /etc/fstab
sudo systemctl daemon-reload && sudo mount /opt/misu
cd /opt/misu && sudo ./install.sh
```

### Driving the guest from the host

SSH goes to `127.0.0.1:2222` as the guest user. If sshd isn't up yet, ask the
user to log in. `test-in-vm` sets up a key for access without a password. A
`Host` entry in `~/.ssh/config` (HostName 127.0.0.1, Port 2222, User,
IdentityFile) shortens it to `ssh <alias>`.

```sh
ssh -p 2222 <user>@127.0.0.1
# commands inside the running session need its environment; wm startup
# exports it to the systemd user manager, so import it from there:
ssh -p 2222 <user>@127.0.0.1 'export $(systemctl --user show-environment | grep -E "^(WAYLAND_DISPLAY|WM_SOCK|DISPLAY)="); misu-wm-config >/dev/null; wm msg reload'
```

To take a screenshot of the VM's display over QMP, the VM needs a display
without GL: the default `sdl,gl=on` window answers "no surface". So start the
VM with `test/vm.sh -display egl-headless`, or use `grim` in the guest over
SSH:

```sh
printf '%s\n' '{"execute":"qmp_capabilities"}' \
  '{"execute":"screendump","arguments":{"filename":"/tmp/vm.png","format":"png"}}' \
  | socat -t2 - UNIX-CONNECT:"${RICE_VM_DIR:-$HOME/.cache/rice-vm}/qmp.sock"
```

Then read `/tmp/vm.png`. Key input works through the same socket
(`{"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"ret"}]}}`).
