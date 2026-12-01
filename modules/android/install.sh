# android: Android apps through Waydroid (LineageOS 20, Android 13, with Google
# Play), ARM apps through Intel's libhoudini, its network let through ufw.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

install_packages android

# The container, which the Waydroid launcher entry and each app's need.
run systemctl enable --now waydroid-container.service

# Its bridge, waydroid0: the host's DNS and DHCP for it (Waydroid's dnsmasq),
# and its traffic routed out; ufw denies both by default.
run ufw allow in on waydroid0 to any port 53
run ufw allow in on waydroid0 to any port 67 proto udp
run ufw route allow in on waydroid0

# The images, once (~1 GB): LineageOS 20 with Google Play, from Waydroid's
# own channel; Android 13 is what libhoudini below supports.
if [[ ! -e /var/lib/waydroid/images/system.img ]]; then
  run waydroid init -s GAPPS
fi

# ARM apps: Intel's libhoudini into the image's overlay, once. It downloads
# a pinned commit (checked by its MD5) and writes into /var/lib/waydroid.
if [[ ! -e /var/lib/waydroid/overlay/system/lib64/libhoudini.so ]]; then
  run waydroid-extras -a 13 install libhoudini
fi

run bash "$M/android/keylayout.sh" install /var/lib/waydroid

# The Play Store refuses an uncertified device: once, register the Android ID
# that `sudo waydroid-extras certified` prints (with Waydroid running) at
# https://www.google.com/android/uncertified, then restart Waydroid.
