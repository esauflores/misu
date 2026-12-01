# android: stops Waydroid and takes its ufw rules out; with --packages, removes
# it. Its images and Android's data (/var/lib/waydroid, ~/.local/share/waydroid)
# stay: the user's apps and accounts; `waydroid init -f` starts over.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

if installed waydroid; then
  run systemctl disable --now waydroid-container.service || true
fi
run bash "$M/android/keylayout.sh" remove /var/lib/waydroid
if command -v ufw >/dev/null; then
  run ufw delete allow in on waydroid0 to any port 53 || true
  run ufw delete allow in on waydroid0 to any port 67 proto udp || true
  run ufw route delete allow in on waydroid0 || true
fi

remove_packages android
