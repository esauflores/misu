# games: with --packages, removes Steam and the 32-bit drivers, then turns
# multilib off again once no lib32- package is left. Steam's library
# (~/.local/share/Steam: the games, their saves) is the user's and stays.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

remove_packages games
if (( PURGE )) && grep -q '^\[multilib\]' /etc/pacman.conf && ! pacman -Qq | grep -q '^lib32-'; then
  run sed -i '/^\[multilib\]/,/^Include/ s/^/#/' /etc/pacman.conf
fi
