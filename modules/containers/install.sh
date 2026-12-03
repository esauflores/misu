#!/usr/bin/env bash
# containers: Docker and its ufw integration.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

: "${target_user:?}"  # set by install.sh

install_packages containers

# Start Docker on demand. Group membership takes effect at the next login.
run systemctl enable --now docker.socket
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
