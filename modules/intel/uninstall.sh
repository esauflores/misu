#!/usr/bin/env bash
# intel: with --packages, removes the drivers and firmware nothing else needs.
# The other vendors' firmware (linux-firmware) stays removed.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

remove_packages intel
