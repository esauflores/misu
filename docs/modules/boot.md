# Module: boot

## Purpose

- Limine as the boot loader, with an entry for each kernel and each btrfs
  snapshot.
- Snapper snapshots around each package transaction.
- A quiet boot.
- Key repeat by the kernel (`atkbd.softrepeat=1`): it makes the ThinkPad
  L14/L15 stuck-key bug rarer (see [troubleshooting.md](../troubleshooting.md)).
- Hibernation to a swap file on btrfs.

## Packages

`limine`, `limine-mkinitcpio-hook`, `snapper`, `snap-pac`,
`limine-snapper-sync`.

## Installs

| Source | Target | How |
|---|---|---|
| running `/proc/cmdline` | `/etc/kernel/cmdline` | written once, if empty |
| — | `/etc/kernel/cmdline` += `quiet loglevel=3 systemd.show_status=auto rd.udev.log_level=3 atkbd.softrepeat=1` | sed |
| `boot/limine.conf` | the globals at the top of `$ESP/limine.conf` | replaces the lines above the first entry |
| `$ESP/limine.conf` (first run) | `$ESP/limine.conf.pre-misu` | backup |
| `boot/snap-pac.ini` | `/etc/snap-pac.ini` | copy; the old file kept as `.pre-misu` |
| Snapper template | `/etc/snapper/configs/root` | written directly |
| `boot/hibernate/mkinitcpio.conf` | `/etc/mkinitcpio.conf.d/misu-resume.conf` | copy |
| `boot/hibernate/logind.conf` | `/etc/systemd/logind.conf.d/misu-hibernate.conf` | copy |
| `boot/hibernate/sleep.conf` | `/etc/systemd/sleep.conf.d/misu-hibernate.conf` | copy |
| — | `@swap` subvolume at `/swap`, `/swap/swapfile` (RAM size), fstab lines | btrfs |
| — | `resume=UUID=… resume_offset=…` in `/etc/kernel/cmdline` | sed, every run |

`limine-install` runs on the first install only. `limine-update` runs on
every install and uninstall; it rebuilds the initramfs and the entries.

## Services

`snapper-cleanup.timer`, `limine-snapper-sync.service`.

## Uninstall

- Removes: the quiet-boot words, `atkbd.softrepeat=1`, hibernation (the drop-ins, the resume
  words, the swap file, `@swap`, the fstab lines), and the snapshot sync
  service.
- Puts back `limine.conf.pre-misu` and `snap-pac.ini.pre-misu` if present.
- Keeps:
  - Limine and its place in the firmware boot order. Remove it in the
    firmware menu or with `efibootmgr`.
  - The Snapper config and the snapshots. They are the way back from a bad
    update.

## Notes

- **Boot menu.** Limine boots straight in. Press a key in the first second
  to show the menu.
- **Fallbacks.** Each kernel has a fallback-initramfs entry, and each
  snapshot has an entry. The old loader's kernels on the ESP get no more
  updates; the next kernel update deletes them.
- **Snapshots.** snap-pac only, no hourly timeline. Each pacman run makes a
  pre and post pair. Snapper keeps the newest 30 plus 10 important ones.
  `snap-pac.ini` marks a transaction important when it holds a kernel,
  firmware, microcode, mesa, systemd or Limine. `FREE_LIMIT` drops the
  oldest when the disk is under 20% free. The limits are set again on every
  run.
- **Roll back.** Pick the snapshot from before the bad update in the boot
  menu, then run `sudo limine-snapper-restore`.
- **Why Misu writes the config directly.** archinstall already mounts
  `@.snapshots` at `/.snapshots`, and `snapper create-config` refuses that.
- **Hibernation** needs btrfs and the RAM size plus 20 GiB free; else the
  module skips it with a message. The swap file has priority 10, zram 100,
  so zram fills first. The `resume` hook goes after `filesystems` (the file
  is on btrfs); a systemd-based initramfs does not need it. A new RAM size
  makes the file again. The offset is read again on every run.
- **Sleep.** The lid, the sleep key and the bar's Suspend do
  `suspend-then-hibernate`: 2 hours in RAM, then to disk (sooner on a low
  battery).
- Misu owns only the globals at the top of `limine.conf`. The hooks write
  the entries.
