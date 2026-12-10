# Module: apps

## Purpose

The applications and the agent setup:

- desktop apps: Nautilus, LibreOffice, Zed, Brave Origin, herdr, btop,
  Loupe, mpv, Iotas, QGIS;
- network and devices: Tailscale, printing, LocalSend;
- the VM's QEMU;
- agents: the AI CLIs (from mise), Hermes Agent, Archify, the workflow
  skills.

Hermes Agent is the persistent coordinator for research, memory, schedules,
provider routing and delegation.

## Packages

See `modules/apps/packages.txt`. Notable: `obscura-browser-bin` (the
headless browser of `misu-ai-browser-headless`), `ripgrep` (Codex's
search), `qemu-desktop` and `socat` (`test/vm.sh`), `localsend-bin`.

The AI CLIs (`claude`, `codex`), Node, bun, uv, `bw` and `shellcheck` come
from mise: `modules/apps/mise/config.toml`. `mise up` updates them.

## Installs

| Source | Target | How |
|---|---|---|
| `apps/herdr/config.toml` | `~/.config/herdr/config.toml` | link |
| `apps/mimeapps.list` | `~/.config/mimeapps.list` | link |
| `apps/mpv/mpv.conf` | `~/.config/mpv/mpv.conf` | link |
| `apps/mise/config.toml` | `~/.config/mise/config.toml` | link, then `mise install` |
| Hermes installer (network) | `~/.local/bin/hermes`, `~/.hermes/hermes-agent` | script; marker `~/.hermes/.misu-installed` |
| `apps/agents/AGENTS.md` | `~/.hermes/SOUL.md` | link |
| `~/.local/state/rice/hermes-skin.yaml` | `~/.hermes/skins/misu.yaml` | link |
| `apps/codex/unrestricted` | `~/.codex/config.toml` | keys set in place |
| `apps/agents/AGENTS.md` | `~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md` | link, unless the user has a real file there |
| Archify (`npx skills add https://archify.si`) | `~/.agents/skills/archify`, `~/.claude/skills/archify` | copy, then `apps/archify/skin` |
| obra/superpowers, mattpocock/skills | `~/.agents/skills/…`, `~/.claude/skills/…` | copy (`npx skills add`) |
| `apps/hidden.desktop` | `~/.local/share/applications/<app>.desktop` | link, for each hidden app |
| `apps/zed/settings.json` | `~/.config/zed/settings.json` | merged (`merge-settings.js`); Misu's keys win |
| `~/.local/state/rice/zed-theme.json` | `~/.config/zed/themes/misu.json` | link |
| `apps/brave/policies.json` | `/etc/brave/policies/managed/misu.json` | copy |
| `apps/brave/brave-origin-flags.conf` | `~/.config/brave-origin-flags.conf` | link |
| `apps/webapps/misu-youtube.{desktop,png}` | `~/.local/share/applications/`, `~/.local/share/icons/…` | link |
| `~/.local/state/rice/btop.theme` | `~/.config/btop/themes/misu.theme` | link |
| — | `~/.config/btop/btop.conf`: `color_theme`, `theme_background` | keys set in place |

Hermes config keys set: `skills.external_dirs=["~/.agents/skills"]`,
`display.skin=misu`, `nous.guest=false`, `desktop.font_family`,
`desktop.renderer_accessibility=false`,
`desktop.renderer_max_old_space_mb=2048`, `desktop.disable_gpu=false`.

Firewall: port 53317 TCP and UDP (LocalSend) from 10/8, 172.16/12 and
192.168/16 only.

## Services

`tailscaled` (enabled and started), `cups.socket`, `avahi-daemon`.

## Uninstall

- Removes: the skills' copies (`npx skills remove`), the links, Brave's
  policy file, the LocalSend rules, the services, and Hermes's program if
  Misu installed it.
- Keeps: `~/.hermes` (data, memory, sessions, credentials),
  `~/.codex/config.toml`, Zed's `settings.json` (Misu's merged keys stay),
  `btop.conf`.

## Notes

- **Why merges, not links.** Zed and btop rewrite their config files from
  their UIs, which would replace a link. So Misu sets only its keys.
- **Brave Origin** is the only browser, at 0.9 scale (flags file).
- **Zed** replaced VS Code. It runs on Wayland.
- **Loupe and mpv** are the image, video and audio defaults; mpv keeps the
  last frame.
- **Zed defaults:**
  - 0.9 font sizes; panels on the right, 220 px wide;
  - no AI (agents run in herdr), no telemetry;
  - save on focus change, no format on save;
  - Python with Pyrefly and Ruff; the Misu theme.
- **Brave Origin policies:**
  - no built-in password manager or card autofill (Bitwarden does both);
  - a new tab on start;
  - forced extensions: Bitwarden, uBlock Origin Lite, Enhancer for YouTube,
    Always active Window.

  Switch on Brave's hosted uBlock Origin by hand at
  `brave://settings/extensions/v2`.
- **Hermes options:** `nous.guest=false` because the Nous guest trial shows a
  Terms notice that does not close. The renderer heap ceiling makes the
  renderer reload after a long session, before the machine freezes. GPU
  always on, because a failed GPU relaunch makes Hermes draw in software on
  every later start.
- **Global rules.** `apps/agents/AGENTS.md` is the rules file of Claude
  Code, Codex and Hermes (answers in ASD-STE100 at about 80%).
- **Archify skin** (`apps/archify/skin`):
  - `misu.css`: dark only; zoom and Export are the only controls;
  - `misu.js`: a diagram size limit, the node card beside its node, an ERD
    table's fields, the legend and zoom in the corners;
  - a shorter `SKILL.md`.

  Archify's browser check needs `ARCHIFY_CHROME` (set in `zshrc`).
- **Hidden apps** in the launcher: Qt and v4l test tools, qt6ct, foot's
  client and server, `limine-snapper-restore`, and the LibreOffice parts
  other than Calc and Writer.
- **Workflow skills.** `misu-coding` (shared, in `modules/wm/skills/`) is for
  architecture, system design, stack choices, refactors, performance work,
  competing fixes, Python style and spikes. `apps` adds
  systematic-debugging, verification-before-completion, handoff and
  writing-for-agents.
- Printing: CUPS starts on demand; Avahi finds network printers;
  Gutenprint and Foomatic are generic drivers; cups-pdf adds a PDF printer.
- After install: sign in to Brave Origin, Zed, Claude and Codex, and set the
  git identity.
