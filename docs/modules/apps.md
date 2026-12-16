# Module: apps

## Purpose

The applications and the agent setup:

- desktop apps: Nautilus, LibreOffice, Zed, Brave Origin, herdr, btop,
  Loupe, mpv, Iotas, QGIS;
- network and devices: Tailscale, printing, LocalSend;
- the VM's QEMU;
- agents: the AI CLIs `claude` and `pi` (from mise), the providers, Hermes
  Agent, Archify, the workflow skills.

Hermes Agent is the persistent coordinator for research, memory, schedules,
provider routing and delegation.

## Packages

See `modules/apps/packages.txt`. Notable: `ripgrep` (search), `qemu-desktop` and `socat` (`test/vm.sh`), `localsend-bin`.

The AI CLIs (`claude`, `pi`), Node, bun, uv, `bw` and `shellcheck` come from
mise: `modules/apps/mise/config.toml`. `mise up` updates them.

## Installs

| Source | Target | How |
|---|---|---|
| `apps/herdr/config.toml` | `~/.config/herdr/config.toml` | link |
| `apps/mimeapps.list` | `~/.config/mimeapps.list` | link |
| `apps/mpv/mpv.conf` | `~/.config/mpv/mpv.conf` | link |
| `apps/bun/bunfig.toml` | `~/.bunfig.toml` | link |
| — | `~/.npmrc`: `min-release-age=7` | key set in place |
| `apps/mise/config.toml` | `~/.config/mise/config.toml` | link, then `mise install` |
| `apps/providers/setup` | the Hermes provider entry `buffet` and the tier aliases `work`, `plan` and `deep` | script, run as the user; reads the key in `~/.config/misu/keys`, which stays the user's |
| Hermes plugin `claude-subscription-directsdk` | `~/.hermes/plugins/` | `hermes plugins install` |
| Hermes installer (network) | `~/.local/bin/hermes`, `~/.hermes/hermes-agent` | script; marker `~/.hermes/.misu-installed` |
| `apps/agents/AGENTS.md` | `~/.hermes/SOUL.md` | link |
| `~/.local/state/rice/hermes-skin.yaml` | `~/.hermes/skins/misu.yaml` | link |
| `apps/pi/models.json` | `~/.pi/agent/models.json` | link |
| `apps/pi/setup` | the pi extensions `pi-claude-bridge`, `pi-subagents`, `pi-context-view` and `cc-safety-net`; `~/.pi/agent/claude-bridge.json`, `~/.pi/agent/extensions/subagent/config.json`, the `claude-bridge` key in `~/.pi/agent/auth.json`, the `subagents` key in `~/.pi/agent/settings.json` | script, run as the user; `--remove` undoes it |
| Archify (`npx skills add https://archify.si`) | `~/.agents/skills/archify` | copy, then `apps/archify/skin` |
| obra/superpowers, mattpocock/skills | `~/.agents/skills/…` | copy (`npx skills add`) |
| `apps/hidden.desktop` | `~/.local/share/applications/<app>.desktop` | link, for each hidden app |
| `apps/zed/settings.json` | `~/.config/zed/settings.json` | merged (`merge-settings.mts`); Misu's keys win |
| `~/.local/state/rice/zed-theme.json` | `~/.config/zed/themes/misu.json` | link |
| `apps/brave/policies.json` | `/etc/brave/policies/managed/misu.json` | copy |
| `apps/brave/brave-origin-flags.conf` | `~/.config/brave-origin-flags.conf` | link |
| `apps/webapps/misu-youtube.{desktop,png}` | `~/.local/share/applications/`, `~/.local/share/icons/…` | link |
| `~/.local/state/rice/btop.theme` | `~/.config/btop/themes/misu.theme` | link |
| — | `~/.config/btop/btop.conf`: `color_theme`, `theme_background` | keys set in place |

Hermes config keys set: `skills.external_dirs=["~/.agents/skills"]`,
`display.skin=misu`, `nous.guest=false`, `model.default=work`, the aliases
`work`, `plan` and `deep`, the provider entry `buffet`
(`apps/providers/setup`), `delegation.provider=buffet`,
`delegation.model=deepseek-v4.1-flash`, and
`auth.adopt_external_logins=false`.

Firewall: port 53317 TCP and UDP (LocalSend) from 10/8, 172.16/12 and
192.168/16 only.

## Services

`tailscaled` (enabled and started), `cups.socket`, `avahi-daemon`.

## Uninstall

- Removes: the skills' copies (`npx skills remove`), the links, Brave's
  policy file, the LocalSend rules, the services, and Hermes's program if
  Misu installed it.
- Keeps: `~/.hermes` (data, memory, sessions, credentials, the Claude
  subscription plugin), `~/.config/misu/keys` (the provider keys), `~/.pi`
  (pi's sessions and settings), `~/.npmrc`, Zed's
  `settings.json` (Misu's merged keys stay), `btop.conf`.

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
  Terms notice that does not close. Misu uses the Hermes TUI only: the
  installer runs without `--include-desktop`, so it builds no desktop app.
- **Global rules.** `apps/agents/AGENTS.md` is linked to `~/.hermes/AGENTS.md`,
  Hermes's rules file (answers in ASD-STE100 at about 80%). Hermes is the only
  agent tool; Codex is dropped, and the `claude` binary stays only because the
  `plan` and `deep` plugins drive it.
- **Archify skin** (`apps/archify/skin`):
  - `misu.css`: dark only; zoom and Export are the only controls;
  - `misu.js`: a diagram size limit, the node card beside its node, an ERD
    table's fields, the legend and zoom in the corners;
  - a shorter `SKILL.md`.

  Archify's browser check needs `ARCHIFY_CHROME` (set in `zshrc`).
- **Hidden apps** in the launcher: Qt and v4l test tools, qt6ct, foot's
  client and server, `limine-snapper-restore`, and the LibreOffice parts
  other than Calc and Writer.
- **pi** (`npm:@earendil-works/pi-coding-agent`, from mise): a small coding
  agent on the same tiers as Hermes, spelled `misu/work`, `misu/plan` and
  `misu/deep` (`pi --model misu/deep`). `~/.pi/agent/models.json` holds them:
  `misu/work` is BuffetLLM, and the key comes from `~/.config/misu/keys` at
  request time, so the file holds no secret. pi reads `AGENTS.md` with no
  trust decision, and the shared skills in `~/.agents/skills`; this repo's
  own `.agents/skills` needs project trust. Print mode cannot show the trust
  prompt, so pass `-a`, or set `defaultProjectTrust`.
- **pi's Claude tiers.** `misu/plan` (`claude-bridge/claude-sonnet-5-5`) and
  `misu/deep` (`claude-bridge/claude-opus-5-5`) come from the
  `pi-claude-bridge` extension. It runs Claude through the official Agent SDK
  and Claude Code's own login (`claude auth login`), so a turn draws from the
  Claude plan as Hermes's plugin does; it never uses pi's `/login`. Pick the
  `claude-bridge/…` models, never `anthropic/…`: those are pi's own
  provider, billed to an API key. `apps/pi/setup` installs the extension
  (newest past the 7-day release age) and writes two settings:
  - `~/.pi/agent/claude-bridge.json`: run mise's `claude`, not the SDK's
    bundled copy, and keep `~/.claude.json`'s MCP servers out
    (`strictMcpConfig`);
  - `~/.pi/agent/auth.json`, key `claude-bridge` only, the env of bridge
    turns: blank `ANTHROPIC_BASE_URL`, `ANTHROPIC_API_KEY` and
    `ANTHROPIC_AUTH_TOKEN`, so an exported key or gateway cannot move them
    off the plan; and `CLAUDE_CODE_ENTRYPOINT=pi-claude-bridge` with
    `CLAUDE_CODE_DISABLE_ARTIFACT=1`, as Hermes's plugin names itself
    `hermes-agent`. Under the SDK's default `sdk-*` names the 5-hour window
    drains about 2x faster per token (anthropics/claude-code#97074, open).
    Anthropic has not said the override is allowed; to drop it, delete the
    two keys there and in `apps/pi/setup`.

  An installed extension is left alone: pi records `^VERSION`, and npm
  refuses that range while the version is under 7 days old. `pi update`
  moves it on.
- **pi's cache misses.** A change to `AGENTS.md`, a skill or plan mode makes
  the next bridge turn send the whole conversation again, uncached. An
  extension that adds a message to every request breaks the cache on every
  turn. None of Misu's pi extensions does that: the bridge, pi-subagents,
  and herdr's `~/.pi/agent/extensions/herdr-agent-state.ts`, which only
  reports pi's state to herdr.
- **pi's subagents.** pi has none of its own ("skips features like
  sub-agents", its README). `pi-subagents` adds the `subagent` tool and the
  agents `scout`, `researcher`, `evidence-auditor`, `worker`, `reviewer`,
  `oracle` and `delegate`. `apps/pi/setup` sets, in `~/.pi/agent/settings.json`
  key `subagents`:
  - `defaultModel` `buffet/deepseek-v4.1-flash`: children run on `misu/work`
    whatever the parent's tier, as Hermes's `delegate_task` does. A
    `misu/plan` parent with a `scout` child was tested: the child ran on
    BuffetLLM.
  - the agents that start the `claude`, `codex` or `cursor-agent` CLIs
    (`claude-code`, `codex-exec`, `cursor-agent` and their `-writer` forms)
    are off: Claude goes through the bridge, and the other two are not in
    Misu.

  `~/.pi/agent/extensions/subagent/config.json` turns off `share`, which
  uploads a session to a GitHub Gist. `researcher` and `evidence-auditor`
  need `pi-web-access`, which Misu does not install.
- **pi's safety net.** `cc-safety-net` blocks a tool call before it runs when
  it would destroy data (for example `rm -rf` outside the working directory)
  or read a secret (SSH keys, `.env`, cloud and agent credentials). It
  parses the command, so wrapping it does not hide it. It is not a sandbox.
  Foreground subagents load none of pi's extensions, so
  `subagents.defaultSubagentOnlyExtensions` in `~/.pi/agent/settings.json`
  loads it in every child; a foreground and a background child were tested
  and blocked. Its logs go to `~/.cc-safety-net/logs/`. Only its pi extension
  runs: its CLI (`npx cc-safety-net`, update checks and rulebook downloads)
  is not used.
- **pi's context view.** `pi-context-view` adds `/context`: what fills the
  window (base prompt, tools, extension additions).
- **The bridge and the rest of pi.** These come from the bridge's README:
  - pi's `modelOverrides` are outside what the bridge supports: they only
    change pi-side fields. The `misu/` names are such a field, and they
    pass the test; recheck them after a bridge update.
  - Claude Code's permission rules and PreToolUse hooks do not apply to
    bridge turns; pi runs the tools.
  - The hooks in `~/.claude/settings.json` run inside bridge turns. herdr's
    Claude hook does not change the pane: herdr keeps the pane as `pi`,
    because pi's herdr extension holds the pane's lifecycle.
  - The bridge keeps its session pointers in
    `~/.pi/agent/claude-bridge/sessions/`, and pi-subagents its run records
    in `~/.pi/agent/missions/`. They are the user's history, so
    `apps/pi/setup --remove` keeps them.
- **Why `misu/`.** pi's `--model` matches an exact id first, then any id or
  name that contains the text. A bare `deep` also matches
  `deepseek-v4.1-flash`, and pi picked that one. `misu/deep` is in one name
  only. No provider is called `misu`, so pi does not split the prefix off;
  a provider of that name would break the tiers.
- **Workflow skills.** `misu-coding` (shared, in `modules/wm/skills/`) is for
  architecture, system design, stack choices, refactors, performance work,
  competing fixes, Python style and spikes. `apps` adds
  systematic-debugging, verification-before-completion, handoff and
  writing-for-agents.
- **Providers, straight.** Hermes and pi each talk to the provider, with no
  gateway between them. One key file per provider lives in
  `~/.config/misu/keys` (mode 600, the user's; the installer writes none),
  and `apps/providers/setup` copies each one into Hermes and sets the tier
  aliases. The provider is `buffet` (`https://api.buffetllm.com/v1`); OVH's
  AI Endpoints needs a key for every chat call, so nothing uses it. For a
  fresh install, write the key file first:

  ```sh
  install -d -m700 ~/.config/misu/keys
  read -rs "k?BuffetLLM key: "; echo
  printf %s "$k" > ~/.config/misu/keys/buffet
  chmod 600 ~/.config/misu/keys/buffet
  unset k
  /opt/misu/modules/apps/providers/setup
  ```
- **Model tiers.** Hermes names three tiers as aliases: `work` (default,
  DeepSeek V4.1 Flash at BuffetLLM), `plan` (Claude Sonnet) and `deep`
  (Claude Opus), the last two through the `claude-subscription-directsdk`
  plugin. The plugin runs each `plan` and `deep` turn through the official
  `claude` CLI, so Anthropic bills it against the Claude plan's Agent SDK
  allowance. Do not give Hermes the Claude Code login: borrowed-login tokens
  bill as extra usage outside the plan. A tier alias names one provider and
  one model, so changing a provider means changing its key file and its
  provider entry, not a combo.
- **Minimum release age.** npm (`~/.npmrc`, also used by `pi install` and
  `npx`) and bun (`~/.bunfig.toml`) install only versions published at least
  7 days ago; mise (`minimum_release_age`) at least 24 hours ago, for its
  `npm:` tools (pi) too, because mise picks the version itself. The npm
  registry is where self-spreading attacks publish poisoned versions, and one
  install pulls a deep tree of packages, so it gets the longer window. mise
  installs mostly vendor binaries with release provenance, and a shorter
  window brings their fixes sooner. An exact npm version younger than 7 days
  fails with `ETARGET`; without a version, npm takes the newest one old
  enough. To install a newer version once:
  `npm install --min-release-age=0 PKG`, or for bun,
  `bun add --minimum-release-age=0 PKG`.
- Printing: CUPS starts on demand; Avahi finds network printers;
  Gutenprint and Foomatic are generic drivers; cups-pdf adds a PDF printer.
- After install: sign in to Brave Origin, Zed and Claude, and set the git
  identity.
