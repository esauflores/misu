#!/usr/bin/env bash
# bar: removes the Quickshell config link.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

unlink_ours "$home/.config/quickshell/misu"
run rm -rf "$M/bar/.qmlls-build" "$M/bar/.qmlls.ini"
remove_packages bar
