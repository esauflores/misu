#!/usr/bin/env bash
# wm: removes the session entry, the compositor config and fuzzel links, the misu-* commands
# and their agent skills.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

run rm -f /usr/share/wayland-sessions/misu.desktop /usr/local/bin/wm /usr/local/bin/misu-keyboard-reset \
  /usr/share/polkit-1/actions/org.misu.keyboard-reset.policy
unlink_ours "$home/.config/wm/config.json"
as_user rm -f "$home/.local/state/rice/wm-config.json" "$home/.local/state/rice/wm-session.json" "$home/.local/state/rice/bar-mode" "$home/.local/state/rice/notifications-mode"
unlink_ours "$home/.config/fuzzel/fuzzel.ini"
unlink_ours "$home/.config/xdg-desktop-portal-wlr/config"
unlink_ours "$home/.config/xdg-desktop-portal/portals.conf"
# Include retired commands whose source disappeared before this uninstall.
for f in "$home"/.local/bin/*; do
  target=$(readlink "$f" || true)
  [[ -L $f && ($target == "$M/wm/bin/"* || $target == "$M/wm/ai/"*) ]] || continue
  unlink_ours "$f"
done
unlink_ours "$home/.local/bin/misu-sidecar"
for skill in "$home"/.agents/skills/*; do
  [[ -L $skill && $(readlink "$skill") == "$M/wm/skills/"* ]] || continue
  name=${skill##*/}
  # An older install's link in ~/.claude/skills points at ~/.agents/skills
  link_=$home/.claude/skills/$name
  if [[ -L $link_ && $(readlink "$link_") == "$home/.agents/skills/$name" ]]; then as_user rm "$link_"; fi
  unlink_ours "$home/.agents/skills/$name"
done
for agent in "$home"/.claude/agents/*.md "$home"/.codex/agents/*.toml; do
  if [[ -L $agent && $(readlink "$agent") == "$M/wm/agents/"* ]]; then unlink_ours "$agent"; fi
done

remove_packages wm
