#!/usr/bin/env bash
# boot: puts back the limine.conf and snap-pac.ini from before Misu, if there
# were ones, stops the snapshot entries and removes hibernation (its swap file,
# @swap, the resume hook and words, the lid and sleep settings). Limine stays
# installed and in the boot order (removing a boot loader is for the firmware menu or efibootmgr, by
# hand), and the Snapper config and its snapshots stay: they're the way back
# from a bad update.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" --uninstall "${d##*/}" "$@"; }

run systemctl disable --now limine-snapper-sync.service || true
# The quiet boot's words and the kernel's key repeat leave the kernel command
# line (limine-update, at the end, writes it into the entries).
for word in quiet loglevel=3 systemd.show_status=auto rd.udev.log_level=3 atkbd.softrepeat=1; do
  if grep -qw -- "$word" /etc/kernel/cmdline 2>/dev/null; then
    run sed -i "1s/ $word\b//" /etc/kernel/cmdline
  fi
done
# Hibernation: the sleep and lid settings, the resume hook and words, the swap
# file and its @swap subvolume. limine-update, at the end, rebuilds the
# initramfs and the entries without them.
run rm -f /etc/systemd/logind.conf.d/misu-hibernate.conf /etc/systemd/sleep.conf.d/misu-hibernate.conf \
  /etc/mkinitcpio.conf.d/misu-resume.conf
if grep -qE '\bresume(_offset)?=' /etc/kernel/cmdline 2>/dev/null; then
  run sed -i -E '1s/ ?\bresume(_offset)?=\S*//g' /etc/kernel/cmdline
fi
if grep -q '^/swap/swapfile ' /proc/swaps; then run swapoff /swap/swapfile; fi
if grep -Eq '^/swap/swapfile\s|^\S+\s+/swap\s' /etc/fstab; then
  run sed -i -E '\#^/swap/swapfile\s#d; \#^\S+\s+/swap\s#d' /etc/fstab
fi
if mountpoint -q /swap; then
  if (( DRY_RUN )); then echo "+ delete the swap file and the @swap subvolume, unmount /swap"
  else
    fs_dev=$(findmnt -nvo SOURCE /swap)
    rm -f /swap/swapfile
    umount /swap
    top=$(mktemp -d)
    mount -o subvolid=5 "$fs_dev" "$top"
    btrfs subvolume delete "$top/@swap"
    umount "$top"; rmdir "$top" /swap
    systemctl daemon-reload
  fi
fi
# snap-pac's packaged config back.
if [[ -f /etc/snap-pac.ini.pre-misu ]]; then
  run mv /etc/snap-pac.ini.pre-misu /etc/snap-pac.ini
fi
esp=$(bootctl --print-esp-path 2>/dev/null || echo /boot)
if [[ -f $esp/limine.conf.pre-misu ]]; then
  run mv "$esp/limine.conf.pre-misu" "$esp/limine.conf"
fi
run limine-update
