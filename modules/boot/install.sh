#!/usr/bin/env bash
# boot: Limine as the boot loader, booting straight in (menu on a key press),
# with entries for every kernel and btrfs snapshot, and Snapper taking those
# snapshots around every package transaction. The way back from a bad update is
# Limine's own entries (each kernel's fallback initramfs, the snapshots): once
# limine-mkinitcpio-hook takes over, nothing writes the previous loader's
# kernels to the ESP any more, and the next kernel update deletes them.
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }

# The generated entries need a kernel command line, so write it before the
# packages' hook first runs. Take it once from the running boot, minus what the
# old boot loader added itself.
if [[ ! -s /etc/kernel/cmdline ]]; then
  cmdline=$(tr ' ' '\n' </proc/cmdline | grep -Ev '^(initrd|BOOT_IMAGE)=|^$' | paste -sd ' ')
  if (( DRY_RUN )); then echo "+ write /etc/kernel/cmdline: $cmdline"
  else install -d /etc/kernel; printf '%s\n' "$cmdline" >/etc/kernel/cmdline; fi
fi

# A quiet boot: no kernel or service messages on the console, where they'd
# show again between the login and the session's first frame.
quiet_boot=(quiet loglevel=3 systemd.show_status=auto rd.udev.log_level=3)
# Key repeat made by the kernel, not by the keyboard controller: ThinkPad L14
# and L15 ECs sometimes lose a key's release and repeat it for ever, every
# other key dead until a suspend (bugs.gentoo.org/873163); this makes it
# rarer. atkbd is built in, so a command line word, not a modprobe.d option.
for word in "${quiet_boot[@]}" atkbd.softrepeat=1; do
  if [[ -s /etc/kernel/cmdline ]] && ! grep -qw -- "$word" /etc/kernel/cmdline; then
    if (( DRY_RUN )); then echo "+ add $word to /etc/kernel/cmdline"
    else sed -i "1s/\$/ $word/" /etc/kernel/cmdline; fi
  fi
done

# Hibernation, where / is btrfs: a swap file the size of the RAM, in its own
# top-level subvolume @swap (beside @ and @home, so snapshots of / leave it out
# and a rollback keeps it), mounted at /swap. Its priority, 10, is under zram's
# 100, so zram takes swapped pages first. The resume hook (mkinitcpio drop-in)
# and resume=, resume_offset= on the command line find the image at boot; the
# offset is read from the file on every run. limine-update, below, rebuilds the
# initramfs and the entries with them.
if [[ $(findmnt -no FSTYPE /) == btrfs ]]; then
  swapfile=/swap/swapfile
  ram=$(awk '/^MemTotal:/ { print $2 }' /proc/meminfo)
  size_g=$(( (ram + 1048575) / 1048576 ))  # GiB, rounded up
  fs_uuid=$(findmnt -no UUID /)
  fs_dev=$(findmnt -nvo SOURCE /)
  free_g=$(( $(df --output=avail -B1G / | tail -n1) ))
  if [[ ! -f $swapfile ]] && (( free_g < size_g + 20 )); then
    echo "boot: only ${free_g}G free; hibernation needs ${size_g}G for its swap file and 20G to spare. Skipped." >&2
  else
    run install -Dm644 "$M/boot/hibernate/mkinitcpio.conf" /etc/mkinitcpio.conf.d/misu-resume.conf
    run install -Dm644 "$M/boot/hibernate/logind.conf" /etc/systemd/logind.conf.d/misu-hibernate.conf
    run install -Dm644 "$M/boot/hibernate/sleep.conf" /etc/systemd/sleep.conf.d/misu-hibernate.conf

    if ! grep -Eq '^[^#]\S*\s+/swap\s' /etc/fstab; then
      if (( DRY_RUN )); then echo "+ create subvolume @swap on $fs_dev, mount it at /swap (fstab)"
      else
        top=$(mktemp -d)
        mount -o subvolid=5 "$fs_dev" "$top"
        [[ -d $top/@swap ]] || btrfs subvolume create "$top/@swap"
        umount "$top"; rmdir "$top"
        install -d -m755 /swap
        printf 'UUID=%s\t/swap\tbtrfs\tsubvol=/@swap,noatime\t0 0\n' "$fs_uuid" >>/etc/fstab
        systemctl daemon-reload
      fi
    fi
    if (( ! DRY_RUN )) && ! mountpoint -q /swap; then mount /swap; fi

    # A file of another size (the RAM changed) is made again.
    if [[ -f $swapfile ]] && (( $(stat -c %s "$swapfile") != size_g * 1073741824 )); then
      if grep -q "^$swapfile " /proc/swaps; then run swapoff "$swapfile"; fi
      run rm -f "$swapfile"
    fi
    if [[ ! -f $swapfile ]]; then run btrfs filesystem mkswapfile --size "${size_g}g" "$swapfile"; fi
    if ! grep -Eq "^$swapfile\s" /etc/fstab; then
      echo "+ add $swapfile (pri=10) to /etc/fstab"
      (( DRY_RUN )) || printf '%s\tnone\tswap\tdefaults,pri=10\t0 0\n' "$swapfile" >>/etc/fstab
    fi
    if ! grep -q "^$swapfile " /proc/swaps; then run swapon --priority 10 "$swapfile"; fi

    # map-swapfile needs root, so a dry run only says what it sets.
    if (( DRY_RUN )); then
      echo "+ set resume=UUID=$fs_uuid resume_offset=<btrfs inspect-internal map-swapfile -r $swapfile> in /etc/kernel/cmdline"
    else
      words="resume=UUID=$fs_uuid resume_offset=$(btrfs inspect-internal map-swapfile -r "$swapfile")"
      if ! grep -q -- " $words\( \|$\)" /etc/kernel/cmdline; then
        echo "+ set $words in /etc/kernel/cmdline"
        sed -i -E '1{s/ ?\bresume(_offset)?=\S*//g; s/$/ '"$words"'/}' /etc/kernel/cmdline
      fi
    fi
  fi
fi

esp=$(bootctl --print-esp-path 2>/dev/null || echo /boot)
conf=$esp/limine.conf

# Keep a limine.conf that predates Misu for uninstall. Taken before the packages
# go in, since their hook writes a fresh one.
if [[ -f $conf && ! -f $conf.pre-misu ]]; then run cp "$conf" "$conf.pre-misu"; fi

install_packages boot

# First run only: copy Limine to the ESP and put it first in the firmware's
# boot order.
if [[ ! -f $esp/EFI/limine/limine_x64.efi ]]; then run limine-install; fi

# Misu's globals replace whatever sits above the first entry; the entries are
# regenerated from the installed kernels and snapshots.
if (( DRY_RUN )); then
  echo "+ set the globals in $esp/limine.conf from $M/boot/limine.conf"
else
  { cat "$M/boot/limine.conf"; echo; [[ -f $conf ]] && sed -n '/^\//,$p' "$conf"; } >"$conf.new"
  mv "$conf.new" "$conf"
fi
run limine-update

# snap-pac marks a transaction important by the packages in it, and its stock
# config names none. Keep the packaged file for uninstall.
if [[ -f /etc/snap-pac.ini && ! -f /etc/snap-pac.ini.pre-misu ]] && ! cmp -s "$M/boot/snap-pac.ini" /etc/snap-pac.ini; then
  run cp /etc/snap-pac.ini /etc/snap-pac.ini.pre-misu
fi
run install -Dm644 "$M/boot/snap-pac.ini" /etc/snap-pac.ini

# Snapper's root config, written directly: archinstall already mounts the
# @.snapshots subvolume at /.snapshots, which `snapper create-config` refuses.
# Snapshots come from snap-pac only (no hourly timeline). Each pacman run makes
# a pre/post pair, and one Misu install is a dozen runs, so the newest 30 are
# kept (15 pairs), plus 10 important ones (snap-pac.ini's packages) under their
# own limit. Without qgroups SPACE_LIMIT doesn't apply; FREE_LIMIT still drops
# the oldest when the filesystem is under 20% free. The limits are re-applied on
# every run, so changing them here reaches existing installs.
# Skipped where / isn't btrfs.
if [[ ! -f /etc/snapper/configs/root && $(findmnt -no FSTYPE /) == btrfs ]]; then
  if (( DRY_RUN )); then echo "+ write /etc/snapper/configs/root and register it"
  else
    [[ -d /.snapshots ]] || btrfs subvolume create /.snapshots
    sed -e 's/^ALLOW_GROUPS=.*/ALLOW_GROUPS="wheel"/' \
        -e 's/^SYNC_ACL=.*/SYNC_ACL="yes"/' \
        /usr/share/snapper/config-templates/default | install -Dm640 /dev/stdin /etc/snapper/configs/root
    sed -i 's/^SNAPPER_CONFIGS=.*/SNAPPER_CONFIGS="root"/' /etc/conf.d/snapper
    chmod 750 /.snapshots
  fi
fi
if [[ -f /etc/snapper/configs/root || $DRY_RUN == 1 ]]; then
  run snapper -c root set-config NUMBER_LIMIT=30 NUMBER_LIMIT_IMPORTANT=10 TIMELINE_CREATE=no
  run systemctl enable --now snapper-cleanup.timer limine-snapper-sync.service
fi
