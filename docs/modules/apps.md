# Module: apps

## Purpose

The applications and the agent setup:

- desktop apps: Nautilus, LibreOffice, Zed, Brave Origin, herdr, btop,
  Loupe, mpv, Iotas, QGIS;
- network and devices: Tailscale, printing, LocalSend;
- the VM's QEMU;
- agents: the AI CLIs `claude` and `pi` (from mise), the provider keys,
  Archify, the workflow skills.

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
| `apps/pi/models.json` | `~/.pi/agent/models.json` | link |
| `apps/agents/AGENTS.md` | `~/.pi/agent/AGENTS.md` | link |
| `apps/pi/setup` | the pi extensions `pi-claude-bridge`, `pi-subagents` and `cc-safety-net` from npm, and Misu's fork of `pi-claude-code` (cloned into `~/.local/share/misu/pi-claude-code`, with `apps/pi/pi-claude-code.patch`); `~/.pi/agent/claude-bridge.json`, `~/.pi/agent/extensions/subagent/config.json`, the `claude-bridge` key in `~/.pi/agent/auth.json`, the `subagents` key in `~/.pi/agent/settings.json` | script, run as the user; `--remove` undoes it |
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

Firewall: port 53317 TCP and UDP (LocalSend) from 10/8, 172.16/12 and
192.168/16 only.

## Services

`tailscaled` (enabled and started), `cups.socket`, `avahi-daemon`.

## Uninstall

- Removes: the skills' copies (`npx skills remove`), the links, Brave's
  policy file, the LocalSend rules and the services.
- Keeps: `~/.config/misu/keys` (the provider keys), `~/.pi` (pi's sessions,
  settings and global rules), `~/.npmrc`, Zed's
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
- **Global rules.** `apps/agents/AGENTS.md` is linked to
  `~/.pi/agent/AGENTS.md`, pi's user instructions file (answers in ASD-STE100
  at about 80%, the conversation cues, the tiers and the skills). The main
  agent only coordinates: it proposes the subagents, their tasks and tiers,
  waits for approval, briefs them (goal, decisions, files, rules, a
  done-check), verifies the diff itself, and edits no file itself, not even
  a one-line fix. The rules came from a review by `misu/plan` and
  `misu/deep`, with `misu/deep`'s view first where they differed. A plan
  names a limit L of subagent runs. Each subagent gets a size class with a
  time limit and a tool-call budget (`timeoutMs`, `toolBudget`; small 10
  min and 15/25 calls, medium 20 min and 30/50), from pi-subagents' own
  settings, outside agent frameworks' defaults (OpenAI Agents 10 turns,
  CrewAI 25) and Misu's task-agent evals (p90 under 30 s and 9 turns),
  with headroom for DeepSeek. The main agent tells the user when a
  subagent passes a limit or is stopped.
  A provider error (429, 401, 5xx, budget) stops the work on that tier: no
  retries, a report, and a tier change only with approval. A Safety
  section binds subagents too: no commit, push, PR or delete without that
  exact approval, the stricter of two AGENTS.md files wins, a check changes
  nothing, and no private data goes into external requests. A subagent knows itself by
  `PI_SUBAGENT_CHILD=1`, which `pi-subagents` sets, and does its task. pi is the
  only agent tool; Codex is dropped, and the `claude` binary stays only
  because pi-claude-bridge drives it for `misu/plan` and `misu/deep`.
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
  agent with three tiers, spelled `misu/work`, `misu/plan` and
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
  Claude plan; it never uses pi's `/login`. Pick the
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
    `CLAUDE_CODE_DISABLE_ARTIFACT=1`. Under the SDK's default `sdk-*` names
    the 5-hour window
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
  - `defaultModel` `buffet/deepseek-v4.1-flash-1214`: children run on `misu/work`
    whatever the parent's tier. A `misu/plan` parent with a `scout` child was
    tested: the child ran on BuffetLLM.
  - the agents that start the `claude`, `codex` or `cursor-agent` CLIs
    (`claude-code`, `codex-exec`, `cursor-agent` and their `-writer` forms)
    are off: Claude goes through the bridge, and the other two are not in
    Misu.

  `~/.pi/agent/extensions/subagent/config.json` turns off `share`, which
  uploads a session to a GitHub Gist, and sets `timeoutMs` to 20 minutes,
  the backstop for a run with no limit of its own (the default is 30). `researcher` and `evidence-auditor`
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
- **pi's look.** `pi-claude-code` gives pi a Claude Code-style TUI: tool
  cards, rich diffs, a two-line status line (`/statusline`), the CC Dark,
  CC Light and Catppuccin themes (`/settings` → Theme), and `/context`,
  what fills the window. `/ccstyle` sets it up, `/ccstyle off` brings back
  pi's own look, and `/ccstyle diag` shows which extension patched what.
  Its settings are in `~/.pi/agent/pi-cc-extensions.json` and
  `~/.pi/agent/statusline.json`, the user's. Do not install another UI
  package with it (`pi-open-tui`, for example): they patch the same
  components, and the one loaded last wins silently. npm skips the install
  script of its `sharp` dependency (not in npm's `allowScripts`); image
  features may fail.
- **pi's scrolling.** `apps/pi/setup` sets `fullscreenWheelScrollLines` to
  3 in `~/.pi/agent/settings.json`: each wheel or touchpad event moves 3
  lines. pi's default, `"auto"`, moves 1 line per event and speeds up for
  a fast wheel, but it treats events less than 5 ms apart as one wheel
  notch. foot sends a touchpad flick in such clumps, so under `"auto"` a
  fast flick moved less than a slow drag (a recorded flick: 61 lines,
  against 138 with 3). Rendering was never the limit: a scroll step takes
  about 5 ms, also in a 2.3 MB session.
- **pi-claude-code is Misu's fork.** Upstream's working line has a verb
  shimmer that redraws the whole view about 60 times a second during a
  turn, and each redraw grows with the session's history (up to a whole
  core in a session of several hours). The fork's patch
  (`apps/pi/pi-claude-code.patch`):
  - `workingShimmer`, off by default: the verb in one solid colour, the
    status refreshed at most 4 times a second;
  - `toolSpinnerIntervalMs`, 250 by default (upstream: 80): each spinner
    step is a full render;
  - the code-block, user-message and sticky-prompt wrappers return the same
    lines when nothing changed (upstream built new arrays on every frame,
    and the sticky-prompt markers piled up in pi's cached lines).
  - `\r` progress frames folded line by line: upstream's
    `/[^\n]*\r[^\n]*/g` costs time quadratic in line length, and ran over
    every tool card when a session opened (3.4 s of this repo's 2.4 MB
    session). Opening it: 10 s upstream, 5 s with the fork.

  Against upstream, pi's CPU in % of a core: waiting on a tool, 21 -> 8
  (fresh session) and 26 -> 6 (after three long replies); typing in a
  2.2 MB session, 34-39 -> 27, the echo 8-10 -> 6 ms. Set
  `"workingShimmer": true` or `"toolSpinnerIntervalMs": 80` in
  `~/.pi/agent/pi-cc-extensions.json` for upstream's animations. `apps/pi/setup` clones
  upstream's tag (`cc_tag`, now `v1.8.0`), applies the patch, installs the
  dependencies without pi's own packages (a second `pi-tui` would break its
  Loader patch), and installs that folder. A new tag needs the patch
  checked against it.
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
  `deepseek-v4.1-flash-1214`, and pi picked that one. `misu/deep` is in one name
  only. No provider is called `misu`, so pi does not split the prefix off;
  a provider of that name would break the tiers.
- **Workflow skills.** `misu-coding` (shared, in `modules/wm/skills/`) is for
  architecture, system design, stack choices, refactors, performance work,
  competing fixes, Python style and spikes. `apps` adds
  systematic-debugging, verification-before-completion, handoff and
  writing-for-agents.
- **Providers, straight.** pi talks to the provider, with no gateway in
  between. One key file per provider lives in `~/.config/misu/keys` (mode
  600, the user's; the installer writes none), and `apps/pi/models.json`
  reads it at request time. The provider is `buffet`
  (`https://api.buffetllm.com/v1`); OVH's AI Endpoints needs a key for every
  chat call, so nothing uses it. For a fresh install, write the key file
  first:

  ```sh
  install -d -m700 ~/.config/misu/keys
  read -rs "k?BuffetLLM key: "; echo
  printf %s "$k" > ~/.config/misu/keys/buffet
  chmod 600 ~/.config/misu/keys/buffet
  unset k
  ```
- **Model tiers.** pi names four tiers: `misu/work` (default, DeepSeek V4.1
  Flash at BuffetLLM), `misu/work-fallback` (Claude Haiku, for when
  BuffetLLM fails, for example over its budget), `misu/plan` (Claude Sonnet)
  and `misu/deep` (Claude Opus), the last three through `pi-claude-bridge`.
  `misu/work` still names only DeepSeek: pi matched `--model misu/work` to
  it, not to `misu/work-fallback` (tested). The bridge runs each Claude
  turn through the official `claude` CLI, so Anthropic bills it
  against the Claude plan's Agent SDK allowance. A tier names one provider
  and one model, so changing a provider means changing its key file and its
  model entry, not a combo.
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
