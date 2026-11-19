#!/usr/bin/env bash
# bar: the Quickshell bar, config name misu.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

install_packages bar
link "$M/bar" "$home/.config/quickshell/misu"
# Zed's QML server: Quickshell fills .qmlls.ini (gitignored) with its import
# paths while the bar runs, and qmlls-build turns that into .qmlls-build for
# .zed/settings.json; before the bar's first run there is nothing to build.
as_user touch "$M/bar/.qmlls.ini"
if (( DRY_RUN )) || grep -q '^buildDir=' "$M/bar/.qmlls.ini"; then
  as_user "$M/bar/qmlls-build"
fi
