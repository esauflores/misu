#!/usr/bin/env bash
# apps: removes the links, Brave Origin's policies, the Hermes program,
# CUPS's and Avahi's services and LocalSend's firewall rules.
# These are the user's and stay: Hermes's data in ~/.hermes, the provider keys
# in ~/.config/misu/keys, pi's data in ~/.pi, and ~/.npmrc (min-release-age
# stays).
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

# The skills' copies for Hermes (Archify and the workflow skills), while
# mise's npx is still there.
as_user env HOME="$home" bash -c 'cd && mise exec -- npx -y skills@latest remove archify systematic-debugging verification-before-completion handoff writing-for-agents --global --yes' || true
# pi's extensions and their settings, while mise's pi is still there.
as_user env HOME="$home" bash -c "cd && mise exec -- $M/apps/pi/setup --remove" || true
unlink_ours "$home/.config/herdr/config.toml"
unlink_ours "$home/.config/mimeapps.list"
unlink_ours "$home/.config/mpv/mpv.conf"
unlink_ours "$home/.bunfig.toml"
unlink_ours "$home/.config/mise/config.toml"
# pi's provider file; its sessions, auth and settings in ~/.pi are the user's.
unlink_ours "$home/.pi/agent/models.json"
# Hermes: Misu's links, and the program only when Misu installed it. Its data,
# memory, sessions and credentials stay, so a later install restores the same
# setup. Without the SOUL.md link, Hermes writes its default SOUL.md again.
unlink_ours "$home/.hermes/SOUL.md"
if [[ -L $home/.hermes/skins/misu.yaml ]]; then as_user rm "$home/.hermes/skins/misu.yaml"; fi
if [[ -f $home/.hermes/.misu-installed ]]; then
  as_user rm -f "$home/.local/bin/hermes" "$home/.hermes/.misu-installed"
  as_user rm -rf "$home/.hermes/hermes-agent"
fi
for app in \
  qv4l2 qvidcap qt6ct assistant designer linguist qdbusviewer footclient foot-server limine-snapper-restore \
  libreoffice-startcenter libreoffice-base libreoffice-draw libreoffice-impress libreoffice-math; do
  unlink_ours "$home/.local/share/applications/$app.desktop"
done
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

run systemctl disable --now tailscaled || true
run systemctl disable --now cups.socket cups.service avahi-daemon || true
for net in 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16; do
  for proto in tcp udp; do
    run ufw delete allow proto "$proto" from "$net" to any port 53317 || true
  done
done

remove_packages apps
