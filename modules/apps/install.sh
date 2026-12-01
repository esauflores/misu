#!/usr/bin/env bash
# apps: herdr, Zed (defaults merged into its settings), default applications, Brave Origin's flags and policies,
# AI CLIs (from mise), Archify, fast-anything and workflow skills.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

# bw, shellcheck and the AI CLIs moved to mise (below); drop the packages that used to
# provide them.
for pkg in bitwarden-cli-bin claude-code openai-codex deepseek-harness-bin shellcheck; do
  if installed "$pkg"; then as_user yay -Rns --noconfirm "$pkg"; fi
done
install_packages apps
# Tailscale's daemon; `tailscale up` signs in. Docker starts on first use of
# its socket, and the docker group lets the user run it without root (from
# the next login).
run systemctl enable --now tailscaled docker.socket
run usermod -aG docker "$target_user"
# Docker's iptables rules bypass ufw, so a published port (-p 8080:80) is
# open to the network whatever ufw says. ufw-docker adds rules to
# /etc/ufw/after{,6}.rules that send container traffic through ufw: published
# ports stay closed from outside until `ufw-docker allow <container> <port>`
# or `ufw route allow`. It changes the files (with a backup) only when they
# differ, so re-running is safe.
# After a kernel upgrade the reload waits for the reboot (see base).
run ufw-docker install
if [[ -d /usr/lib/modules/$(uname -r) ]]; then run ufw reload; fi

link "$M/apps/herdr/config.toml" "$home/.config/herdr/config.toml"
link "$M/apps/mimeapps.list" "$home/.config/mimeapps.list"
link "$M/apps/mpv/mpv.conf" "$home/.config/mpv/mpv.conf"
# Runtimes (Node LTS, bun, uv), Bitwarden's bw, shellcheck and the AI CLIs
# (claude, codex) come from mise, the shell module's tool manager; `mise up` updates them.
link "$M/apps/mise/config.toml" "$home/.config/mise/config.toml"
# mise and npx fetch and run code from the network, so without_sudo.
without_sudo as_user env HOME="$home" bash -c 'cd && mise install -y'
# Codex as unrestricted as Claude Code here: no sandbox, no approval prompts
# (keys set in its config, the rest of the file left as Codex wrote it).
as_user "$M/apps/codex/unrestricted" "$home/.codex/config.toml"
# Global rules for Claude Code and Codex (apps/agents/AGENTS.md: answers in
# ASD-STE100 Simplified Technical English, about 80%). A file of the user's
# own in either place is kept.
for f in "$home/.claude/CLAUDE.md" "$home/.codex/AGENTS.md"; do
  if [[ -e $f && ! -L $f ]]; then echo "$f is the user's own; Misu's rules (apps/agents/AGENTS.md) not linked." >&2; continue; fi
  link "$M/apps/agents/AGENTS.md" "$f"
done
# Archify (https://archify.si), the diagram/explainer skill, for Claude Code
# and Codex: a managed copy in ~/.agents/skills (Codex reads it) and
# ~/.claude/skills, tracked in ~/.agents/.skill-lock.json. Re-running updates it.
without_sudo as_user env HOME="$home" bash -c 'cd && mise exec -- npx -y skills@latest add https://archify.si --skill archify --agent codex --agent claude-code --global --copy --yes'
# Misu's Archify, in both copies: its skin (archify/misu.css: always dark,
# hairlines, no shadows, all text in JetBrains Mono, one accent; no
# style, theme, motion or navigation controls but zoom and Export;
# archify/misu.js: diagrams at most 1.12 times their size, the node card
# beside its node, an ERD table's fields in it, the panel filling the
# window with the legend and zoom in its bottom corners; no Node index, no
# selecting) and a shorter SKILL.md
# (just the diagram: few nodes, short labels, no cards; explainers only when
# asked).
as_user "$M/apps/archify/skin" "$home/.agents/skills/archify" "$home/.claude/skills/archify"
# fast-anything's skill (https://github.com/EL4CTEO/fast-anything), the same way:
# it teaches the scan, port, verify, enable loop of the fast-anything CLI
# (from mise, above). Its MCP server is left out; the skill and CLI do the same.
without_sudo as_user env HOME="$home" bash -c 'cd && mise exec -- npx -y skills@latest add EL4CTEO/fast-anything --skill fast-anything --agent codex --agent claude-code --global --copy --yes'
# Workflow skills, the same way. From obra/superpowers: systematic-debugging
# (root cause before any fix) and verification-before-completion (a command's
# output before any "done"). From mattpocock/skills: grill-me (a plan
# questioned a round at a time; it only calls grilling, so both go in),
# handoff (the session summed up for a fresh agent) and writing-for-agents
# (how to write skills and AGENTS.md).
without_sudo as_user env HOME="$home" bash -c 'cd && mise exec -- npx -y skills@latest add obra/superpowers --skill systematic-debugging --skill verification-before-completion --agent codex --agent claude-code --global --copy --yes'
without_sudo as_user env HOME="$home" bash -c 'cd && mise exec -- npx -y skills@latest add mattpocock/skills --skill grill-me --skill grilling --skill handoff --skill writing-for-agents --agent codex --agent claude-code --global --copy --yes'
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
# Zed runs on Wayland (wm shows it only its launcher's seat); older installs
# linked an entry over the system one that ran it on X11.
unlink_ours "$home/.local/share/applications/dev.zed.Zed.desktop"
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
    "$M/apps/zed/merge-settings.js" "$M/apps/zed/settings.json" "$home/.config/zed/settings.json"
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
