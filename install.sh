#!/usr/bin/env bash
# Install Misu from its checkout at /opt/misu. Each module in modules/<name>/ has its packages.txt, an install.sh
# that installs those packages and links its config from $HOME into this
# checkout, and an uninstall.sh that undoes it. This script holds the shared
# helpers and runs the modules in order; module scripts run alone delegate here.
#
#   sudo ./install.sh [--dry-run] [module...]              all modules by default
#   sudo ./install.sh --uninstall [--packages] [module...] same as ./uninstall.sh
#
# Idempotent. --dry-run prints every operation and changes nothing (no root needed).
# --packages also removes the modules' packages that nothing else needs.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
M=$ROOT/modules
MODULES=(base intel boot wm greeter bar theme shell apps containers games android)

selected_module() { [[ " ${selected[*]} " == *" $1 "* ]]; }

DRY_RUN=0 UNINSTALL=0 PURGE=0 selected=()
for arg; do
  case $arg in
    --dry-run) DRY_RUN=1 ;;
    --uninstall) UNINSTALL=1 ;;
    --packages) PURGE=1 ;;
    -*) echo "unknown option: $arg" >&2; exit 1 ;;
    *)
      if [[ $arg == *[[:space:]]* || " ${MODULES[*]} " != *" $arg "* ]]; then
        echo "unknown module: $arg" >&2
        exit 1
      fi
      selected+=("$arg")
      ;;
  esac
done
if (( ! ${#selected[@]} )); then selected=("${MODULES[@]}"); fi

if (( ! DRY_RUN && EUID != 0 )); then echo "Run via sudo: sudo $0 $*" >&2; exit 1; fi

# sudo sets SUDO_USER; pkexec (how agents get root on the host) sets PKEXEC_UID.
if [[ -n ${SUDO_USER:-} ]]; then target_user=$SUDO_USER
elif [[ -n ${PKEXEC_UID:-} ]]; then target_user=$(id -nu "$PKEXEC_UID")
else target_user=$USER; fi
if [[ $target_user == root ]]; then echo "Run via sudo or pkexec from your user account, not as root." >&2; exit 1; fi

# Every user's links point into the checkout, so it lives at one stable path
# (a symlink to it is fine; pwd -P resolves it).
PREFIX=/opt/misu
if [[ $ROOT != "$PREFIX" ]]; then
  msg="Misu belongs at $PREFIX, not $ROOT. Move it: sudo mv $ROOT $PREFIX && sudo chown -R $target_user: $PREFIX"
  if (( DRY_RUN )); then echo "warning: $msg" >&2; else echo "$msg" >&2; exit 1; fi
fi

home=$(getent passwd "$target_user" | cut -d: -f6)
user_uid=$(id -u "$target_user")

run() { printf '+ '; printf '%q ' "$@"; printf '\n'; (( DRY_RUN )) || "$@"; }
as_user() { if (( DRY_RUN )); then printf '+ sudo -u %q ' "$target_user"; printf '%q ' "$@"; printf '\n'; else sudo -u "$target_user" "$@"; fi; }
user_bus() { as_user env XDG_RUNTIME_DIR="/run/user/$user_uid" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$user_uid/bus" "$@"; }
# A real directory where the link goes is the user's: ln would nest the link
# inside it, so stop and say so instead (-T makes ln refuse too).
link() {
  if [[ -d $2 && ! -L $2 ]]; then echo "$2 is a directory, not Misu's link; move it away and re-run." >&2; return 1; fi
  as_user install -d "$(dirname "$2")"; as_user ln -sfnT "$1" "$2"
}

# Remove a link only if it points into this checkout, so user files are left alone.
unlink_ours() { if [[ -L $1 && $(readlink "$1") == "$ROOT"/* ]]; then as_user rm "$1"; fi; }

# Exact name only: pacman -Q also answers for a package that provides it
# (visual-studio-code-bin provides code).
installed() { [[ $(pacman -Qq "$1" 2>/dev/null) == "$1" ]]; }
# A list file's entries: one per line, without comments and blank lines.
list_file() { grep -Ev '^[[:space:]]*(#|$)' "$1" 2>/dev/null || true; }
module_packages() { list_file "$M/$1/packages.txt"; }

# Install the calling module's packages.txt.
# --nominimumreleaseage: the AUR cooldown (base/paru/paru.conf) is for the
# routine upgrade of what is already installed, not for a package this run asks
# for by name at a time the user chose. Without it, an AUR package pushed in the
# last 7 days would fail the install (exit 1), after its repo packages were
# already in.
install_packages() {
  local pkgs; mapfile -t pkgs < <(module_packages "$1")
  if (( ${#pkgs[@]} )); then
    as_user paru -S --needed --noconfirm --removemake --nominimumreleaseage "${pkgs[@]}"
    # --needed keeps an earlier install reason; a module's own packages are
    # explicit, so removing whatever pulled one in first can't take it along.
    run pacman -D --asexplicit --quiet "${pkgs[@]}"
  fi
}

# With --packages, remove the module's installed packages; -u skips any that
# another package still depends on.
remove_packages() {
  (( PURGE )) || return 0
  local p pkgs=()
  for p in $(module_packages "$1"); do installed "$p" && pkgs+=("$p"); done
  if (( ${#pkgs[@]} )); then run pacman -Rnsu --noconfirm "${pkgs[@]}"; fi
}

if (( UNINSTALL )); then
  for (( i = ${#MODULES[@]} - 1; i >= 0; i-- )); do
    m=${MODULES[i]}
    selected_module "$m" || continue
    echo "== uninstall $m"
    source "$M/$m/uninstall.sh"
  done
  echo 'Uninstall complete.'
  exit 0
fi

# Check partial installs before changing packages or services. A prerequisite
# can already be present or be installed earlier in this run.
missing_prerequisite() {
  echo "$1 requires $2. Include the $3 module in the install command." >&2
  exit 1
}

if selected_module apps && ! selected_module shell && ! command -v mise >/dev/null; then
  missing_prerequisite apps mise shell
fi
if selected_module greeter; then
  if ! selected_module base && ! command -v qs >/dev/null; then
    missing_prerequisite greeter Quickshell base
  fi
  if ! selected_module wm && { [[ ! -x /usr/local/bin/wm || ! -x $home/.local/bin/misu-wm-config ]] ||
      [[ ! -r ${XDG_CONFIG_HOME:-$home/.config}/wm/config.json ]]; }; then
    missing_prerequisite greeter 'the Misu wm session' wm
  fi
fi
for m in containers apps; do
  if selected_module "$m" && ! selected_module base && ! command -v ufw >/dev/null; then
    missing_prerequisite "$m" ufw base
  fi
done

# paru runs as the user and calls sudo for pacman itself, which would ask for the
# password again on every call. For this run only, the user may run pacman
# through sudo without one; the rule goes when the script exits, however it does.
# Any pacman means root (pacman -U of a crafted package), so remote code the
# modules run as the user goes through without_sudo.
sudoers=/etc/sudoers.d/zz-misu-install
allow_pacman() {
  if (( DRY_RUN )); then echo "+ allow $target_user password-less sudo pacman ($sudoers)"; return; fi
  printf '%s ALL=(root) NOPASSWD: /usr/bin/pacman\n' "$target_user" >"$rule"
  visudo -cqf "$rule"
  install -m440 "$rule" "$sudoers"
}
# Run a command with the rule gone and the user's cached sudo ticket (from
# typing `sudo ./install.sh` in this terminal) dropped, then put the rule back.
without_sudo() {
  local status=0
  run rm -f "$sudoers"; as_user sudo -K
  "$@" || status=$?
  allow_pacman
  return "$status"
}
if (( ! DRY_RUN )); then
  rule=$(mktemp)
  trap 'rm -f "$sudoers" "$rule"' EXIT
  trap 'exit 130' INT TERM
fi
allow_pacman

# paru installs every module's packages, so bootstrap it and sync once up front.
# The AUR is its only source. rust goes first: paru builds with cargo, which both
# rust and rustup provide, and wm needs rust anyway.
if ! command -v paru >/dev/null; then
  if (( DRY_RUN )); then echo '+ bootstrap paru from the AUR';
  else
    run pacman -S --needed --noconfirm base-devel git rust
    # A fresh directory of the user's, so nothing of theirs is in the way or removed.
    build=$(as_user mktemp -d)
    as_user git clone https://aur.archlinux.org/paru.git "$build/paru"
    as_user bash -lc "cd '$build/paru' && makepkg -si --noconfirm"
    run rm -rf "$build"
  fi
fi

# --nominimumreleaseage for the first sync too. paru upgrades the repositories
# first and refuses the held-back AUR packages after; it exits 1 then, which
# would stop this script (set -e) with the repos already moved.
as_user paru -Syu --noconfirm --removemake --nominimumreleaseage

for m in "${MODULES[@]}"; do
  selected_module "$m" || continue
  echo "== install $m"
  source "$M/$m/install.sh"
done

echo 'Install complete. Reboot to start the greetd session.'
