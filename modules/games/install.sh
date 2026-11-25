# games: Steam, with the multilib repository it comes from and the Intel GPU's
# 32-bit drivers. Steam is an X11 app (wm's xwayland-satellite runs it).
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

# multilib holds Steam and every lib32- package; pacman.conf ships it commented
# out. Enabled once, then a full sync (-Syu, never -Sy alone: a partial upgrade).
if grep -q '^#\[multilib\]' /etc/pacman.conf; then
  run sed -i '/^#\[multilib\]/,/^#Include/ s/^#//' /etc/pacman.conf
  run pacman -Syu --noconfirm
fi
install_packages games
