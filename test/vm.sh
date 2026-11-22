#!/usr/bin/env bash
# Arch test VM under KVM. The first run (or --iso) boots the Arch ISO for archinstall;
# later runs boot the disk. The repo is shared live over 9p (tag "rice"), guest SSH
# is on 127.0.0.1:2222 and QMP on $dir/qmp.sock. Extra arguments go to qemu.
#
# The window's app id is rice-vm, so the host compositor can open it full screen
# (a niri rule) and toggle that with its own key. The guest starts at the host's
# resolution, so full screen is pixel for pixel. SDL runs on Wayland (not
# XWayland), so Ctrl+Alt+G's grab asks the host to pass Super shortcuts to the
# guest; press it again to release.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
dir=${RICE_VM_DIR:-$HOME/.cache/rice-vm}
disk=$dir/arch.qcow2
iso=$dir/archlinux-x86_64.iso
ovmf=/usr/share/edk2/x64

[[ -w /dev/kvm ]] || { echo '/dev/kvm is missing or not writable' >&2; exit 1; }
mkdir -p "$dir"
[[ -f $dir/OVMF_VARS.fd ]] || cp "$ovmf/OVMF_VARS.4m.fd" "$dir/OVMF_VARS.fd"
[[ -f $disk ]] || { qemu-img create -f qcow2 "$disk" 40G; set -- --iso "$@"; }

# Host resolution from wm, niri or sway; 1920x1080 when none answers.
read -r width height < <({
  if [[ -n ${WM_SOCK:-} ]]; then
    wm msg tree | jq -r '.result | . as $t | .seats[] | select(.id == 0) | .screen as $s | $t.screens[] | select(.id == $s) | "\(.width) \(.height)"'
  elif command -v niri >/dev/null; then
    niri msg --json focused-output | jq -r '.modes[.current_mode] | "\(.width) \(.height)"'
  else
    swaymsg -t get_outputs | jq -r 'map(select(.focused))[0].current_mode | "\(.width) \(.height)"'
  fi
} 2>/dev/null) || true
[[ ${width:-} =~ ^[0-9]+$ ]] || { width=1920 height=1080; }

cdrom=()
if [[ ${1:-} == --iso ]]; then
  shift
  # Downloads to .part and resumes it; a stalled transfer (under 1 KB/s for a
  # minute) retries instead of hanging. RICE_VM_MIRROR picks a closer mirror.
  mirror=${RICE_VM_MIRROR:-https://geo.mirror.pkgbuild.com}/iso/latest
  # A failure that comes back at once (no network, 404) waits a little; ten
  # in a row give up.
  tries=0
  until [[ -f $iso ]]; do
    if (( ++tries > 10 )); then echo "ISO download failed $((tries - 1)) times; giving up" >&2; exit 1; fi
    curl -fL -C - --speed-limit 1024 --speed-time 60 -o "$iso.part" "$mirror/archlinux-x86_64.iso" || { sleep 5; continue; }
    sum=$(curl -fsS "$mirror/sha256sums.txt" | awk '$2 == "archlinux-x86_64.iso" { print $1 }')
    if [[ $(sha256sum "$iso.part" | cut -d' ' -f1) == "$sum" ]]; then mv "$iso.part" "$iso"
    else echo 'ISO checksum mismatch; downloading again' >&2; rm -f "$iso.part"; fi
  done
  cdrom=(-drive "if=none,id=cd,media=cdrom,readonly=on,file=$iso" -device "ide-cd,drive=cd,bootindex=0")
fi

SDL_VIDEODRIVER=wayland SDL_VIDEO_DRIVER=wayland SDL_VIDEO_WAYLAND_WMCLASS=rice-vm SDL_APP_ID=rice-vm \
  exec qemu-system-x86_64 \
  -name rice-vm -machine q35,accel=kvm -cpu host -smp 4 -m 8G \
  -drive "if=pflash,format=raw,readonly=on,file=$ovmf/OVMF_CODE.4m.fd" \
  -drive "if=pflash,format=raw,file=$dir/OVMF_VARS.fd" \
  -drive "if=none,id=hd,format=qcow2,discard=unmap,file=$disk" -device virtio-blk-pci,drive=hd,bootindex=1 \
  "${cdrom[@]}" \
  -device "virtio-vga-gl,xres=$width,yres=$height" -display sdl,gl=on,show-cursor=off \
  -device virtio-tablet-pci -device virtio-keyboard-pci \
  -nic user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:2222-:22 \
  -virtfs "local,path=$ROOT,mount_tag=rice,security_model=none" \
  -audiodev pipewire,id=snd -device intel-hda -device hda-duplex,audiodev=snd \
  -qmp "unix:$dir/qmp.sock,server=on,wait=off" \
  "$@"
