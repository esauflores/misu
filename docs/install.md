# The installer

`install.sh` at the top of the checkout installs Misu. `uninstall.sh` runs
`install.sh --uninstall`. Each module's own scripts delegate to them.

## Usage

```sh
sudo ./install.sh                        # every module
sudo ./install.sh bar theme              # only these
sudo modules/bar/install.sh              # the same as ./install.sh bar
./install.sh --dry-run [module…]         # print each operation; no root needed
sudo ./uninstall.sh [--packages] [module…]
pkexec /opt/misu/install.sh wm           # how agents get root on the host
```

- Put the checkout at `/opt/misu` (a symlink to it is fine). Elsewhere
  the script stops; `--dry-run` only warns.
- Run it through `sudo` or `pkexec` from the user's account. The target user
  comes from `SUDO_USER` or `PKEXEC_UID`. The script refuses root alone.
- `--packages` (uninstall only) also removes the module's packages that no
  other package needs (`pacman -Rnsu`).

## Order

Modules install in this order and uninstall in the reverse order:

```
base intel boot wm greeter bar theme shell apps containers games android
```

The order matters: `wm` builds the compositor before `greeter` points at the
session, and `theme` runs `misu-wall restore` from `wm`.

## Steps of one run

1. Parse the arguments. An unknown module or option stops the run.
2. Check the prerequisites of a partial install (below).
3. Allow the user `sudo pacman` with no password, for this run only
   (`/etc/sudoers.d/zz-misu-install`). A trap removes the rule on exit.
4. Bootstrap paru from the AUR if it is missing.
5. `paru -Syu` once.
6. Source each selected module's `install.sh`.

Steps 5 and 6 pass `--nominimumreleaseage`: the 7-day AUR cooldown
(`modules/base/paru/paru.conf`) is for the routine upgrade, not for an install
that names its packages. Without the flag paru exits 1 on the held-back AUR
packages, which would stop the installer. See [modules/base.md](modules/base.md).

## Prerequisites of a partial install

| Module | Needs | From |
|---|---|---|
| `apps` | `mise` | `shell` |
| `greeter` | `qs` (Quickshell) | `base` |
| `greeter` | `/usr/local/bin/wm`, `misu-wm-config`, `~/.config/wm/config.json` | `wm` |
| `apps`, `containers` | `ufw` | `base` |

The check passes when the tool is present or its module is in the same run.

## Helpers

`install.sh` defines these. Module scripts use only them for changes, so
`--dry-run` prints every change.

| Helper | Does |
|---|---|
| `run CMD…` | prints `+ CMD`, runs it as root (not in a dry run) |
| `as_user CMD…` | runs CMD as the target user |
| `user_bus CMD…` | `as_user` with the user's `XDG_RUNTIME_DIR` and D-Bus (for `systemctl --user`, `gsettings`) |
| `link SRC DEST` | `ln -sfnT` as the user; refuses when DEST is a real directory |
| `unlink_ours PATH` | removes PATH only if it is a link into the checkout |
| `installed PKG` | true if exactly PKG is installed (not a provider) |
| `install_packages MOD` | `paru -S --needed` the module's `packages.txt`, then marks them explicit |
| `remove_packages MOD` | with `--packages`: removes the module's installed packages |
| `without_sudo CMD…` | runs CMD with the pacman rule removed and the user's sudo ticket dropped |

Variables: `ROOT` (the checkout), `M` (`$ROOT/modules`), `home`,
`target_user`, `user_uid`, `DRY_RUN`, `PURGE`.

## Rules for module scripts

- Keep each script idempotent: it runs again after every change.
- Write for one version, installed from zero on a new Arch system.
- Each `uninstall.sh` undoes only what its `install.sh` does now. When a
  feature leaves Misu, remove its steps from both scripts, and clean the
  host by hand once.
- Run code from the network (cargo builds, `mise install`, `npx`, Hermes's
  installer) through `without_sudo`. Any pacman call is root.
- Keep a system file that Misu replaces as `<file>.pre-misu`, and put it
  back in the uninstall (`limine.conf`, `snap-pac.ini`, greetd's
  `config.toml`).
- Mark lines that Misu appends to a shared file, so the uninstall removes
  only them (the `# misu: gnome-keyring` block in `/etc/pam.d/greetd`).
- Check each change with `./install.sh --dry-run <module>`.

The `add-module` skill (`.agents/skills/add-module/`) has the steps to add a
module or a package.

## Module script header

Each module script starts with this line. It lets the script run alone:

```bash
[[ ${BASH_SOURCE[0]} != "$0" ]] || { d=$(cd -- "$(dirname -- "$0")" && pwd -P); exec "$d/../../install.sh" "${d##*/}" "$@"; }
```

`uninstall.sh` uses the same line with `--uninstall`.
