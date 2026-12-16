#!/usr/bin/env bash
# apps: herdr, Zed (defaults merged into its settings), default applications, Brave Origin's flags and policies,
# printing (CUPS), LocalSend and its LAN-only port,
# AI CLIs (from mise), the providers, pi, Archify and workflow skills;
# a 7-day minimum release age for npm and bun.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

# bw, shellcheck and the AI CLIs moved to mise (below); drop the packages that used to
# provide them.
for pkg in bitwarden-cli-bin claude-code openai-codex deepseek-harness-bin shellcheck; do
  if installed "$pkg"; then as_user paru -Rns --noconfirm "$pkg"; fi
done
install_packages apps
run systemctl enable --now tailscaled
# CUPS starts when a program first prints or asks for printers. Avahi (a
# CUPS dependency) finds the network printers; ufw already lets mDNS in.
run systemctl enable cups.socket avahi-daemon
# LocalSend: phones find this laptop by UDP multicast and send over HTTPS,
# both on port 53317. Open it only to the private LAN ranges (RFC 1918), not
# to the internet; the tailnet is open already.
for net in 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16; do
  for proto in tcp udp; do
    run ufw allow proto "$proto" from "$net" to any port 53317 comment 'misu localsend'
  done
done

link "$M/apps/herdr/config.toml" "$home/.config/herdr/config.toml"
link "$M/apps/mimeapps.list" "$home/.config/mimeapps.list"
link "$M/apps/mpv/mpv.conf" "$home/.config/mpv/mpv.conf"
# Runtimes (Node LTS, bun, uv), Bitwarden's bw, shellcheck and the `claude`
# binary (pi-claude-bridge drives it for `plan` and `deep`) come from mise,
# the shell module's tool manager; `mise up` updates them.
link "$M/apps/mise/config.toml" "$home/.config/mise/config.toml"
# npm (global installs, npx, pi's packages) and bun take only package versions
# published at least 7 days ago. The npm registry is where self-spreading
# attacks publish poisoned versions, and one install pulls a deep tree of
# packages nobody chose, so these get the longer window. mise's tools, its
# npm: ones included, follow mise's own 24 hours (apps/mise/config.toml):
# mise picks the version and its install ignores this key. ~/.npmrc can hold
# the user's registry tokens, so only this key is set there.
link "$M/apps/bun/bunfig.toml" "$home/.bunfig.toml"
npmrc="$home/.npmrc"
if (( DRY_RUN )); then
  echo "+ set min-release-age=7 in $npmrc"
else
  as_user touch "$npmrc"
  if grep -q '^min-release-age *=' "$npmrc"; then as_user sed -i 's|^min-release-age *=.*|min-release-age=7|' "$npmrc"
  else printf 'min-release-age=7\n' | as_user tee -a "$npmrc" >/dev/null; fi
fi
# mise and npx fetch and run code from the network, so without_sudo.
without_sudo as_user env HOME="$home" bash -c 'cd && mise install -y'
# The AI providers, straight: pi holds its own keys, one file per provider in
# ~/.config/misu/keys (the user's; the installer never writes one). `work` is
# BuffetLLM; `plan` and `deep` are Claude (below). Pi reads the shared skills
# in ~/.agents/skills and AGENTS.md itself.
link "$M/apps/pi/models.json" "$home/.pi/agent/models.json"
# The global rules (apps/agents/AGENTS.md), pi's user instructions file.
link "$M/apps/agents/AGENTS.md" "$home/.pi/agent/AGENTS.md"
# pi's extensions: pi-claude-bridge gives the Claude tiers, `misu/plan`
# (Sonnet) and `misu/deep` (Opus), through the official Agent SDK and Claude
# Code's own login (`claude auth login`), so turns draw from the Claude plan.
# pi-subagents adds the `subagent` tool, children on `misu/work`.
# apps/pi/setup installs both and writes their settings.
# Network code, so without_sudo.
without_sudo as_user env HOME="$home" bash -c "cd && mise exec -- $M/apps/pi/setup"
# Archify (https://archify.si), the diagram/explainer skill: a
# managed copy in ~/.agents/skills, tracked in ~/.agents/.skill-lock.json.
# Re-running updates it.
without_sudo as_user env HOME="$home" bash -c 'cd && mise exec -- npx -y skills@latest add https://archify.si --skill archify --agent universal --global --copy --yes'
# Misu's Archify, in both copies: its skin (archify/misu.css: always dark,
# hairlines, no shadows, all text in JetBrains Mono, one accent; no
# style, theme, motion or navigation controls but zoom and Export;
# archify/misu.js: diagrams at most 1.12 times their size, the node card
# beside its node, an ERD table's fields in it, the panel filling the
# window with the legend and zoom in its bottom corners; no Node index, no
# selecting) and a shorter SKILL.md
# (just the diagram: few nodes, short labels, no cards; explainers only when
# asked).
as_user "$M/apps/archify/skin" "$home/.agents/skills/archify"
# Workflow skills, the same way. From obra/superpowers: systematic-debugging
# (root cause before any fix) and verification-before-completion (a command's
# output before any "done"). From mattpocock/skills: handoff
# (the session summed up for a fresh agent) and writing-for-agents
# (how to write skills and AGENTS.md).
without_sudo as_user env HOME="$home" bash -c 'cd && mise exec -- npx -y skills@latest add obra/superpowers --skill systematic-debugging --skill verification-before-completion --agent universal --global --copy --yes'
without_sudo as_user env HOME="$home" bash -c 'cd && mise exec -- npx -y skills@latest add mattpocock/skills --skill handoff --skill writing-for-agents --agent universal --global --copy --yes'
# Tools other packages pull in, kept out of the launcher: v4l-utils' Qt test
# apps (ffmpeg needs v4l-utils), qt6ct, which the theme module configures,
# qt6-tools' developer apps (QGIS needs the package), and
# foot's client and server entries (Misu runs plain foot); and the boot
# module's snapshot rollback, run from a terminal when needed. LibreOffice
# ships as one package; keep Calc and Writer in the launcher.
hidden_apps=(
  qv4l2 qvidcap qt6ct assistant designer linguist qdbusviewer footclient foot-server limine-snapper-restore
  libreoffice-startcenter libreoffice-base libreoffice-draw libreoffice-impress libreoffice-math
)
for app in "${hidden_apps[@]}"; do link "$M/apps/hidden.desktop" "$home/.local/share/applications/$app.desktop"; done
# Zed rewrites settings.json from its UI (replacing a link), so Misu's
# defaults (zed/settings.json) are merged into the user's file; Misu's keys
# win. They are: 0.9 of its font sizes; panels on the right, 220 px wide so
# the guide at 120 columns fits beside one on a 1366 px screen; Markdown
# wrapped at it; no fold arrows, minimap, toolbar icons, history arrows,
# collaboration or debugger buttons; no AI (disable_ai: agents run in
# herdr), so no edit predictions or model-provider checks either; no
# telemetry; the launchpad on start rather than the last session's projects;
# saving on focus change, never formatting on save; Python checked by Pyrefly
# and formatted by Ruff (when asked); the extensions it installs (oxc for
# Vite+'s oxlint and oxfmt among them); the Misu theme, matugen's wallpaper
# palette.
if (( DRY_RUN )); then
  echo "+ merge $M/apps/zed/settings.json into $home/.config/zed/settings.json"
else
  as_user env -C "$home" HOME="$home" mise exec -- node \
    "$M/apps/zed/merge-settings.mts" "$M/apps/zed/settings.json" "$home/.config/zed/settings.json"
fi
link "$home/.local/state/rice/zed-theme.json" "$home/.config/zed/themes/misu.json"
# Brave Origin's policies win over every profile's settings: no built-in
# password manager or card autofill (Bitwarden does both), a new tab on
# start rather than the last session's tabs (RestoreOnStartup 5), and these
# extensions, force-installed from the Chrome Web Store: Bitwarden, uBlock Origin
# Lite (the store has no uBlock Origin since MV2 ended; Brave's hosted copy is
# switched on by hand at brave://settings/extensions/v2), Enhancer for YouTube
# and Always active Window.
run install -Dm644 "$M/apps/brave/policies.json" /etc/brave/policies/managed/misu.json
link "$M/apps/brave/brave-origin-flags.conf" "$home/.config/brave-origin-flags.conf"

for app in misu-youtube; do
  link "$M/apps/webapps/$app.desktop" "$home/.local/share/applications/$app.desktop"
  link "$M/apps/webapps/$app.png" "$home/.local/share/icons/hicolor/256x256/apps/$app.png"
done

# btop rewrites btop.conf whenever it quits, so the file stays the user's: set
# only the wallpaper theme and foot's background, adding the keys when btop
# hasn't written its config yet. btop only takes themes from its themes
# folders, so the theme module's matugen output is linked into one.
btop_conf="$home/.config/btop/btop.conf"
btop_theme="$home/.config/btop/themes/misu.theme"
link "$home/.local/state/rice/btop.theme" "$btop_theme"
if (( DRY_RUN )); then
  echo "+ set color_theme=$btop_theme, theme_background=False in $btop_conf"
else
  as_user touch "$btop_conf"
  for kv in "color_theme = \"$btop_theme\"" "theme_background = False"; do
    key=${kv%% *}
    if grep -q "^$key *=" "$btop_conf"; then as_user sed -i "s|^$key *=.*|$kv|" "$btop_conf"
    else printf '%s\n' "$kv" | as_user tee -a "$btop_conf" >/dev/null; fi
  done
fi
