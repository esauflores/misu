# Agent notes

Misu, an Arch Linux rice: wm compositor, Quickshell bar, matugen
palette. The checkout lives at `/opt/misu` (`install.sh` refuses to run from
elsewhere; `--dry-run` only warns) and `install.sh` symlinks config from it into
`$HOME`, so edits under `modules/` are live wherever it is installed.

## Layout

Everything installed belongs to a module in `modules/<name>/`, which has its
`packages.txt`, an `install.sh` (installs those packages, links its user config,
copies its root-owned files to `/etc`, `/usr/share`, `/opt`, enables its
services) and an `uninstall.sh` that undoes it. Module scripts are sourced by the
top-level `install.sh`, which holds the helpers (`run`, `as_user`, `link`,
`unlink_ours`, `install_packages`, `remove_packages`), bootstraps yay and runs
the modules in order; a module script run directly delegates to it.

```sh
sudo ./install.sh                        # every module
sudo ./install.sh bar theme              # just these
sudo modules/bar/install.sh              # same as ./install.sh bar
sudo ./uninstall.sh [--packages] [mod]   # --packages also removes their packages
./install.sh --dry-run [mod]             # prints every operation, no root needed
```

- `base`: build tools, yay, jq, network, Bluetooth, power, PipeWire, Quickshell,
  fonts, XDG user folders (`xdg-user-dirs`), Wi-Fi's regulatory database, zram
  swap, a ufw firewall (incoming denied but from `tailscale0`), fwupd,
  paccache's and reflector's timers, man pages, archive, transfer, drive and
  hardware tools.
  Its uninstall keeps everything.
- `intel`: Intel graphics drivers (mesa, Vulkan, VA-API), microcode and firmware,
  Intel's only (archinstall's every-vendor `linux-firmware` is removed), and a
  udev rule keeping the i915 GPU at 300 MHz or more while it works (at its
  100 MHz floor 2% of frames missed under load)
- `boot`: Limine as the boot loader. Boots straight in; a key press in the
  first second shows the menu. Entries per kernel (each with a fallback
  initramfs) and btrfs snapshot come from `limine-mkinitcpio-hook` and
  `limine-snapper-sync`; they are the fallbacks, since the old loader's kernels
  on the ESP are no longer updated. Misu owns only the globals at the top of
  `limine.conf`. Snapper's `root` config is written directly (snap-pac
  snapshots only, newest 30 kept plus 10 important: `boot/snap-pac.ini` marks
  kernel, firmware, microcode, mesa, systemd and Limine updates) around
  archinstall's `@.snapshots`.
- `greeter`: a Quickshell login screen (username and password) under Cage on
  greetd. Uses `bar`'s Space Grotesk font and `theme`'s wallpaper; it starts
  `modules/wm/bin/misu-session` straight from the checkout.
- `wm`: builds the Rust compositor in `wm/` with cargo, installs it at
  `/usr/local/bin/wm`, and links `modules/wm/config.json` into `~/.config/wm/`.
  The Misu session runs `wm --backend drm`, realtime through rtkit (under
  agents' load a normal thread missed 1% of frames, 0.4% realtime). Startup exports `WM_SOCK`,
  `WAYLAND_DISPLAY` and `DISPLAY` to D-Bus/systemd, restores the wallpaper,
  and starts the bar, polkit, cliphist and swayidle (lock before sleep).
  `misu-wm-config` merges the tracked config with matugen's `wm-colors.json`
  into `~/.local/state/rice/wm-config.json`; the session reads that file.
  Super+Ctrl+Shift+R regenerates it and reloads wm; Super+Ctrl+Shift+Q
  (`wm msg restart`, exit 75) has `misu-session` start wm again, a new build
  included, without the greeter; so does a crash (three in a minute go back to
  the greeter). Apps close with wm, and wm (`--session`) keeps the ones with
  windows in `~/.local/state/rice/wm-session.json`, reopening them in their
  places on the restart (`--restore`). The portal is the upstream
  `xdg-desktop-portal-wlr-git` package, for the initial capture-frame fix
  missing from extra's 0.8.4 build.
  fuzzel, the session entry and `misu-*` commands live here too.
  Seats are independent users (see `wm/README.md`). Seat 0 is the user; seat 1 stays on the
  dedicated AI workspace, which the user can open with Super+0 or its bar dot. An app the user launched sees only seat 0's `wl_seat`;
  one an agent seat launched sees that seat's and seat 0's, so the user can
  work in an agent's apps (QGIS, any Qt or GTK 4 app) but agents never in the
  user's (apps no seat launched, like the ones D-Bus or systemd start, Nautilus included, count as seat 0's; but the desktop portal sees every seat, so the agent answers the file dialogs its own apps open, and its confinement to the AI workspace keeps it out of the user's). One-seat apps an agent launched
  take the user's seat if they keep the first (Brave, Electron), so the agent
  can't drive them, and the agent's if they keep the last (Zed); wm then
  carries the user's input to them through the agent's seat, so the user can
  still work in them. xdg-foreign puts a
  portal's dialog over the window that asked for it. The `misu-ai-*` tools are in
  `ai/`: `misu-ai-seat` drives seat 1 (`open <command>`, `list`, `focus`,
  pointer and keys, `view` (the focused window as text from the apps'
  accessibility tree, with points to click, in place of screenshots), `shot`,
  `workspace`; anything else goes to `wm msg seat 1`; `task "TASK"` hands a
  GUI task to its own clean agent, as below); `misu-ai-browser` runs a seat's own Brave profile, driven over
  DevTools; `misu-ai-editor` a separate Zed instance with the user's settings,
  themes, extensions and trusted projects linked or copied in.
  `skills/misu-ai-seat` teaches GUI agents to use them, with
  `skills/misu-ai-browser` and `skills/misu-ai-editor` for those two; they are linked into
  `~/.agents/skills`, `~/.claude/skills` and `~/.codex/skills`, like
  `skills/misu-ai-metrics`: `misu-ai-metrics [section…]` prints how Misu is doing
  as JSON at any moment (frame pacing over the last minute via `wm msg stats
  peek`, which starts nothing over; wm's, the bar's and the system's CPU,
  memory, temperature, battery and power draw; GPU; top processes; session
  errors), for agents to check before and after a change. `misu-ai-browser
  task "TASK"` hands a web task to its own clean `claude -p` (Haiku;
  `--model luna` runs `codex exec` instead, same prompt: the skill's
  `task.md` with the skill from its first heading on as the whole system
  prompt, Bash only for misu-ai-browser, no MCP, hooks or git status), which
  opens the task's page first and closes its tabs after. Design work in
  Canva and Figma was tried and removed (2026-12-02; its files are in
  `~/.local/share/misu-archive/`). The skill's
  description tells callers, Claude Code and Codex alike, to use it. `misu-ai-editor task "TASK"` does the same for Zed
  (`ai/misu-ai-editor-task.mjs`: the skill's task.md and body as its system prompt, Bash only
  for the `misu-ai-*` commands, the file tools in the caller's folder),
  handed what Zed shows before it starts; `--model luna` runs it in Codex too,
  with the same prompt. `misu-ai-browser-headless` is the headless counterpart in
  Obscura (`apps`' `obscura-browser-bin`; no window, no pointer on a seat):
  code mode, after Cloudflare's, so the agent writes one script per step
  (its one tool, the MCP `run_script`; `do 'SCRIPT'` from a shell) against
  a typed page API, run in `node --permission`, and
  reads back only its logs and what changed; a daemon holds a page per
  agent, and it shims what the engine lacks (dialogs, drag and drop,
  pointermove, named form fields, Files over postMessage). Its `task` and
  skill mirror `misu-ai-browser`'s; `test/browser-eval/run.mjs --tool
  headless` measures it on the same tasks, `headless-check.mjs` without a model.
  No virtual-output workspace, uinput device or separate pointer overlay.
- `bar`: the Quickshell bar (config name `misu`). `services/Wm.qml` follows
  `wm msg subscribe`; workspace actions target seat 0. The rail groups
  related cards behind one button (`popouts/PopoutGroup.qml`): `ai` and
  the brand mark (settings over session); the clock opens the calendar, the
  bell under it the notifications; media always shows, record only while recording. `plugins/agent` is
  the agent seat's card, under the rail's robot (`plugins/ai`, which pulses
  while seat 1 works, its card stacked under AI usage): it has the
  killswitch (while off wm refuses seat 1's commands, and `misu-ai-browser`
  checks it through `wm msg seat 1 busy`). Only the bar can flip it: wm takes
  `pause` only from the bar's process right after a hand clicked it, never
  from a command (an agent's socket clicks don't count).
  `plugins/aiusage`
  polls the `ai-usagebar` CLI for Claude and Codex usage; `plugins/share` asks what
  to share for `wm`'s `misu-share-pick`, the portal's chooser (`wm/xdpw.conf`),
  with fuzzel as a fallback.
- `theme`: matugen config and templates, wallpapers, GTK/Qt/cursor settings
- `shell`: zsh, foot, starship
- `apps`: herdr, mimeapps, Obscura (headless browser for `misu-ai-browser-headless`), Brave Origin (0.9 scale, policies in
  `/etc/brave/policies/managed`: no password manager, forced extensions; the
  only browser), Zed (replaced VS Code; on Wayland, 0.9 font sizes, defaults merged into
  its settings, matugen theme `Misu`), Loupe and mpv (image, video and audio
  defaults; mpv keeps the last frame), Iotas, QGIS, Tailscale,
  Docker with Compose (socket-activated, user in the `docker` group, published ports kept behind ufw by `ufw-docker`), `test/vm.sh`'s QEMU, AI CLIs (Codex unrestricted, like Claude Code; `apps/agents/AGENTS.md` linked as their global rules, `~/.claude/CLAUDE.md` and `~/.codex/AGENTS.md`: answers in ASD-STE100 Simplified Technical English, about 80%), the Archify skill (diagrams and explainers; `apps/archify/skin` puts in, after each install, Misu's look (`misu.css`: dark only, zoom and Export the only controls; `misu.js`: diagrams at most 1.12 times their size, the node card beside its node, an ERD table's fields in it, the panel filling the window with the legend and zoom in its bottom corners; no Node index, no selecting) and a shorter `SKILL.md` (simple diagrams, no cards, explainers only when asked, text in ASD-STE100 at about 80%), and zshrc points `ARCHIFY_CHROME` at Brave for its browser checks), fast-anything (its CLI and skill: hot functions ported to Rust, checked on recorded calls), and workflow skills (systematic-debugging, verification-before-completion, grill-me, handoff, writing-for-agents) for Claude Code and Codex
- `games`: Steam from the multilib repository (enabled by it) with the Intel
  GPU's 32-bit OpenGL and Vulkan drivers, and GE-Proton (`proton-ge-custom-bin`); Steam runs through xwayland-satellite.
  Its uninstall turns multilib off once no `lib32-` package is left.
- `android`: Waydroid (LineageOS 20, Android 13, Google Play image) in a
  container on the stock kernel's binder, ARM apps through Intel's libhoudini
  (`waydroid-extras` from `waydroid-script-git`, which supports only Android 11
  and 13 images), clipboard shared through `python-pyclip`, and ufw rules for
  its `waydroid0` bridge (DNS, DHCP, routing). The Play Store needs the device
  registered once (`sudo waydroid-extras certified`). Uninstall keeps
  `/var/lib/waydroid` and Android's data.

When you add a package or an installed file, put it in its module's
`packages.txt` or `install.sh`, undo it in `uninstall.sh`, and check both with
`--dry-run`.

## Skills

`.agents/skills/` holds the workflows: `add-module`, `add-bar-plugin`,
`test-in-vm`, `browser-eval` (measures agents on web tasks with
`misu-ai-browser`), `editor-eval` (the same for their own Zed with `misu-ai-editor`),
`seat-eval` (GUI apps on their seat with `misu-ai-seat`).

## Rules

- VM testing is optional: before testing a change, ask the user whether they
  want it tested in the VM (see `test-in-vm`) or on the host, their laptop.
  On the host, check with `--dry-run` first, apply only what changed (the files
  or the one step, e.g. installing one policy file) rather than a whole module, and
  get root through `pkexec` (sudo needs a terminal password).
- Never commit or push until the user has verified the change and asked for it,
  every time. Earlier permission does not carry over to the next change.
- Keep every `install.sh` idempotent; they get re-run after changes.
- After a bar change, run `test/bar-check.py` (headless, about two minutes;
  the running bar is left alone): scripted checks. Optional, `--review` adds
  Haiku looking at each card's screenshot (about $0.01).
- Optional, after a wm or animation change: `test/fps-check.py` runs the
  animations in the live session (about two minutes, hands off) and fails a
  scenario missing over 1% of its frames; `--workspace N` adds slides over
  your workspace N.

## Testing in the KVM VM (optional)

`test/vm.sh` boots an Arch VM under KVM with virtio-gpu GL (needed for the
Wayland compositor), in an SDL window with app id `rice-vm` at the host's
resolution. Full screen comes from the host compositor: give app id `rice-vm`
a full-screen window rule (in niri, `window-rule { match app-id="^rice-vm$";
open-fullscreen true; }` in its config). Ctrl+Alt+G grabs keyboard and
pointer so Super shortcuts reach the guest; again to release.
State lives in a VM dir, `~/.cache/rice-vm` by default (`RICE_VM_DIR`
overrides): `arch.qcow2` (40G), UEFI vars, the ISO, and `qmp.sock`. Host needs `qemu-desktop`, `edk2-ovmf` and `socat`,
plus a writable `/dev/kvm`.

```sh
test/vm.sh                     # boot the disk; first run downloads the ISO and boots it
test/vm.sh --iso               # boot the ISO again (reinstall or rescue)
test/vm.sh -display none       # extra args go to qemu; this runs it headless
RICE_VM_DIR=/tmp/x test/vm.sh  # throwaway VM
```

It blocks until the VM powers off. Start it detached,
`setsid -f test/vm.sh >/dev/null 2>&1 </dev/null`, so the VM outlives an agent
session; a plain background job is killed with the session. Run long jobs in
the guest as `systemd-run` units for the same reason. Start over with
deleting `arch.qcow2` in the VM dir.

### First install (the user does this in the window)

In the ISO, run `archinstall` with: minimal profile, btrfs with subvolumes,
systemd-boot, NetworkManager, a regular user in `wheel` (any name), the user's
timezone, extra package `openssh`. After the reboot, as that user, mount the
host checkout at `/opt/misu` and install from it:

```sh
sudo systemctl enable --now sshd
sudo mkdir -p /opt/misu
echo 'rice /opt/misu 9p trans=virtio,version=9p2000.L,nofail 0 0' | sudo tee -a /etc/fstab
sudo systemctl daemon-reload && sudo mount /opt/misu
cd /opt/misu && sudo ./install.sh
```

### Driving the guest from the host

SSH goes to `127.0.0.1:2222` as the guest user. If sshd isn't up yet, ask the
user to log in. `test-in-vm` sets up a key for password-less access; a
`Host` entry in `~/.ssh/config` (HostName 127.0.0.1, Port 2222, User,
IdentityFile) shortens it to `ssh <alias>`.

```sh
ssh -p 2222 <user>@127.0.0.1
# commands inside the running session need its environment; wm startup
# exports it to the systemd user manager, so import it from there:
ssh -p 2222 <user>@127.0.0.1 'export $(systemctl --user show-environment | grep -E "^(WAYLAND_DISPLAY|WM_SOCK|DISPLAY)="); misu-wm-config >/dev/null; wm msg reload'
```

Screenshot of the VM's display over QMP. It needs a non-GL display: the default
`sdl,gl=on` window answers "no surface", so start the VM with
`test/vm.sh -display egl-headless` for this, or use `grim` in the guest over SSH:

```sh
printf '%s\n' '{"execute":"qmp_capabilities"}' \
  '{"execute":"screendump","arguments":{"filename":"/tmp/vm.png","format":"png"}}' \
  | socat -t2 - UNIX-CONNECT:"${RICE_VM_DIR:-$HOME/.cache/rice-vm}/qmp.sock"
```

Then read `/tmp/vm.png`. Key input works through the same socket
(`{"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"ret"}]}}`).
