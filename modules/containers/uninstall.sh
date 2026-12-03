#!/usr/bin/env bash
# containers: stop Docker and remove its ufw rules. Keep container data.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

: "${target_user:?}"  # set by install.sh

run systemctl disable --now docker.socket docker.service || true
run gpasswd -d "$target_user" docker || true
# ufw-docker's rules out of /etc/ufw/after{,6}.rules (backed up beside them).
if command -v ufw-docker >/dev/null; then
  run ufw-docker uninstall || true
  run ufw reload || true
fi

remove_packages containers
