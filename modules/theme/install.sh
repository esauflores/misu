#!/usr/bin/env bash
# theme: matugen palette, GTK/Qt/cursor settings, default wallpaper (also used by
# the greeter and misu-lock).
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

: "${home:?}"  # set by install.sh

install_packages theme

# The cursor, Bibata Modern Ice, from its release: the AUR package ships all
# 12 variants (~320 MiB) for this one (27 MiB). Pinned, and its hash checked.
bibata=v2.0.7
bibata_sha256=a68cae60c4dc706350e194ebc91c5fe48bc7bc9d59e119555834a2a7ee5078ef
if installed bibata-cursor-theme-bin; then as_user yay -Rns --noconfirm bibata-cursor-theme-bin; fi
if [[ $(cat /usr/share/icons/Bibata-Modern-Ice/.misu-version 2>/dev/null) != "$bibata" ]]; then
  tarball=$(mktemp --suffix=.tar.xz)
  run curl -fsSLo "$tarball" "https://github.com/ful1e5/Bibata_Cursor/releases/download/$bibata/Bibata-Modern-Ice.tar.xz"
  (( DRY_RUN )) || sha256sum -c --quiet <<<"$bibata_sha256  $tarball"
  run rm -rf /usr/share/icons/Bibata-Modern-Ice
  run tar -xJf "$tarball" -C /usr/share/icons --no-same-owner
  (( DRY_RUN )) || echo "$bibata" >/usr/share/icons/Bibata-Modern-Ice/.misu-version
  rm -f "$tarball"
fi

link "$M/theme/matugen" "$home/.config/matugen"
link "$M/theme/gtk-3.0/settings.ini" "$home/.config/gtk-3.0/settings.ini"
link "$M/theme/gtk-3.0/gtk.css" "$home/.config/gtk-3.0/gtk.css"
link "$M/theme/gtk-4.0/settings.ini" "$home/.config/gtk-4.0/settings.ini"
link "$M/theme/qt6ct/qt6ct.conf" "$home/.config/qt6ct/qt6ct.conf"

run install -Dm644 "$M/theme/wallpapers/black-hole.png" /usr/share/backgrounds/rice/black-hole.png
# Older installs had it as WebP.
run rm -f /usr/share/backgrounds/rice/black-hole.webp
if [[ ! -e $home/Pictures/Wallpapers/black-hole.png ]]; then
  as_user install -Dm644 "$M/theme/wallpapers/black-hole.png" "$home/Pictures/Wallpapers/black-hole.png"
fi

while read -r key value; do user_bus gsettings set org.gnome.desktop.interface "$key" "$value"; done <<'KEYS'
color-scheme prefer-dark
gtk-theme adw-gtk3-dark
icon-theme Adwaita
cursor-theme Bibata-Modern-Ice
cursor-size 20
KEYS

as_user "$M/wm/bin/misu-wall" restore
