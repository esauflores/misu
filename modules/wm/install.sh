#!/usr/bin/env bash
# wm: the compositor, fuzzel, the misu-* commands and their agent skills, and the
# wayland-sessions entry.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

# The repo's 0.8.4 portal starts two ext-capture frames at once. Upstream
# fixes the startup sequence; transition to its AUR package until extra catches up.
if installed xdg-desktop-portal-wlr; then as_user paru -R --noconfirm xdg-desktop-portal-wlr; fi
install_packages wm
# polkit-gnome's upstream is archived; mate-polkit, its maintained fork, is the
# agent now.
if installed polkit-gnome; then as_user paru -Rns --noconfirm polkit-gnome; fi

# The session starts from the checkout, so it works for every user.
echo "+ install $M/wm/misu.desktop -> /usr/share/wayland-sessions/misu.desktop (@SESSION@=$M/wm/bin/misu-session)"
(( DRY_RUN )) || sed "s|@SESSION@|$M/wm/bin/misu-session|g" "$M/wm/misu.desktop" | install -Dm644 /dev/stdin /usr/share/wayland-sessions/misu.desktop

# Build as the user; put build artifacts outside the shared checkout (9p).
# Crates' build scripts are code from the network, so without_sudo.
without_sudo as_user env CARGO_TARGET_DIR="$home/.cache/misu-wm-build" cargo build --release --locked --manifest-path "$ROOT/wm/Cargo.toml"
run install -Dm755 "$home/.cache/misu-wm-build/release/wm" /usr/local/bin/wm
# The keyboard reset, root's own copy (the checkout is the user's), run from
# the session card through pkexec without a password (see the script).
run install -Dm755 "$M/wm/misu-keyboard-reset" /usr/local/bin/misu-keyboard-reset
run install -Dm644 "$M/wm/keyboard-reset.policy" /usr/share/polkit-1/actions/org.misu.keyboard-reset.policy

link "$M/wm/config.json" "$home/.config/wm/config.json"
link "$M/wm/fuzzel.ini" "$home/.config/fuzzel/fuzzel.ini"
link "$M/wm/xdpw.conf" "$home/.config/xdg-desktop-portal-wlr/config"
link "$M/wm/portals.conf" "$home/.config/xdg-desktop-portal/portals.conf"
# Links to commands the checkout no longer has (renamed or removed) go first.
for link_ in "$home"/.local/bin/*; do
  target=$(readlink "$link_" || true)
  if [[ -L $link_ && ($target == "$M/wm/bin/"* || $target == "$M/wm/ai/"*) && ! -e $link_ ]]; then as_user rm "$link_"; fi
done
# bin holds the desktop's commands, ai the agents' (misu-ai-*; misu-ai-editor-task.mjs, not executable, is misu-ai-editor task's code).
for f in "$M"/wm/bin/* "$M"/wm/ai/*; do
  [[ -f $f && -x $f ]] || continue
  link "$f" "$home/.local/bin/${f##*/}"
done
# Agent skills (skills/<name>/SKILL.md): how AI agents use the misu-* commands,
# e.g. misu-ai-seat for independent input and screenshots. ~/.agents/skills holds them (Codex and Hermes
# read it); ~/.claude/skills gets a link per skill to it, so the rest of that
# folder stays the user's. Links to skills the checkout no longer has go first.
for link_ in "$home"/.agents/skills/*; do
  [[ -L $link_ && $(readlink "$link_") == "$M/wm/skills/"* && ! -e $link_ ]] || continue
  name=${link_##*/}
  if [[ -L $home/.claude/skills/$name && $(readlink "$home/.claude/skills/$name") == "$link_" ]]; then as_user rm "$home/.claude/skills/$name"; fi
  as_user rm "$link_"
done
for skill in "$M"/wm/skills/*/; do
  skill=${skill%/}
  name=${skill##*/}
  link "$skill" "$home/.agents/skills/$name"
  link "$home/.agents/skills/$name" "$home/.claude/skills/$name"
done
# Subagents are gone (misu-ai-browser task and misu-ai-editor task are commands, for Claude Code and
# Codex alike): links to the agents/ folder the checkout had go.
for link_ in "$home"/.claude/agents/*.md "$home"/.codex/agents/*.toml; do
  [[ -L $link_ && $(readlink "$link_") == "$M/wm/agents/"* ]] || continue
  as_user rm "$link_"
done
