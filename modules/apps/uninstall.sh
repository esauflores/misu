#!/usr/bin/env bash
# apps: removes the links and Brave Origin's policies. Codex's config
# (~/.codex/config.toml, unrestricted at install) is the user's and stays.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

# The skills' copies (Archify, fast-anything and the workflow skills) (Claude Code and Codex), while mise's npx is still there.
as_user env HOME="$home" bash -c 'cd && mise exec -- npx -y skills@latest remove archify fast-anything systematic-debugging verification-before-completion grill-me grilling handoff writing-for-agents --global --yes' || true
unlink_ours "$home/.config/herdr/config.toml"
unlink_ours "$home/.config/mimeapps.list"
unlink_ours "$home/.config/mpv/mpv.conf"
unlink_ours "$home/.config/mise/config.toml"
unlink_ours "$home/.claude/CLAUDE.md"
unlink_ours "$home/.codex/AGENTS.md"
for app in \
  qv4l2 qvidcap qt6ct assistant designer linguist qdbusviewer footclient foot-server limine-snapper-restore \
  libreoffice-startcenter libreoffice-base libreoffice-draw libreoffice-impress libreoffice-math; do
  unlink_ours "$home/.local/share/applications/$app.desktop"
done
unlink_ours "$home/.local/share/applications/dev.zed.Zed.desktop"
# Zed's theme link; its settings.json is the user's, Misu's merged keys stay.
if [[ -L $home/.config/zed/themes/misu.json ]]; then as_user rm "$home/.config/zed/themes/misu.json"; fi
# btop's palette theme (the link into ~/.local/state/rice); btop.conf is the user's.
if [[ -L $home/.config/btop/themes/misu.theme ]]; then as_user rm "$home/.config/btop/themes/misu.theme"; fi
unlink_ours "$home/.config/brave-origin-flags.conf"

for app in misu-youtube; do
  unlink_ours "$home/.local/share/applications/$app.desktop"
  unlink_ours "$home/.local/share/icons/hicolor/256x256/apps/$app.png"
done
run rm -f /etc/brave/policies/managed/misu.json

run systemctl disable --now tailscaled docker.socket docker.service || true
run gpasswd -d "$target_user" docker || true
# ufw-docker's rules out of /etc/ufw/after{,6}.rules (backed up beside them).
if command -v ufw-docker >/dev/null; then
  run ufw-docker uninstall || true
  run ufw reload || true
fi

remove_packages apps
