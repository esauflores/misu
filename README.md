# Misu

Misu is an Arch Linux rice: the wm desktop, a Quickshell bar, shell,
applications and matugen color palette. The config files link back to this
checkout, so edits apply immediately.

## Install

Misu lives at `/opt/misu`, owned by the user who edits it, and every user's
config links point there. The installer refuses to run from anywhere else.
Clone it there and run the installer from each account that should get the
rice; it sets up the home of whoever ran sudo.

```sh
sudo pacman -S --needed git
sudo git clone <repo-url> /opt/misu && sudo chown -R "$USER": /opt/misu
cd /opt/misu
sudo ./install.sh                         # every module
sudo ./install.sh bar theme               # just these
./install.sh --dry-run                    # print the plan, change nothing
sudo ./uninstall.sh [--packages] [mod]    # undo; --packages also removes packages
```

The installer installs the packages, sets up Limine and the Quickshell login
screen under Cage, links user config, and seeds the wallpaper palette. The lock screen follows the selected wallpaper and uses Misu colors.

For a clean install, use Archinstall with btrfs subvolumes, systemd-boot (the
`boot` module switches to Limine and keeps systemd-boot as a fallback),
NetworkManager and a regular user in `wheel`, then log in as that user and
follow the steps above. To keep working on it from your projects folder, link
it: `ln -s /opt/misu ~/Projects/misu`.

For a partial install, include any missing prerequisites. The installer checks
them before it updates packages. The `apps` module needs mise from `shell`.
The `greeter` module needs Quickshell from `base` and the Misu session from `wm`.
The `containers` module needs ufw from `base`.

Use `sudo ./install.sh containers` to install Docker separately. If you
installed Docker through `apps`, use `sudo ./uninstall.sh containers` to remove
its Misu integration. Add `--packages` to remove its packages.

## Layout

- `modules/`: `base`, `intel`, `boot`, `greeter`, `wm`, `bar`, `theme`,
  `shell`, `apps`, `containers`, `games` and `android`, each with its
  `packages.txt`, `install.sh` and `uninstall.sh`; `AGENTS.md` says what each holds
- Hermes Agent is installed by `apps` as an optional coordinator; its user data
  stays in `~/.hermes/`
- `wm/`: the compositor (see `wm/README.md`)
- `test/vm.sh`: Arch test VM under KVM
- `docs/`: the reference, one topic per file (start at `docs/README.md`)

Testing in the KVM VM is optional; changes can be tried on the laptop directly
(see `docs/testing.md`). User setup after installation includes signing into Brave Origin (and
switching on uBlock Origin at `brave://settings/extensions/v2`),
Zed, Claude and Codex and setting the git identity.

Every package install or update takes a btrfs snapshot before and after (the
newest 30 are kept, plus 10 important ones), and each shows up in the boot menu: press a key at boot,
pick the one from before a bad update, then `sudo limine-snapper-restore` to
make it the system again.

Misu starts `wm --backend drm`, with foot as the terminal. Keyboard and
startup settings are in `modules/wm/config.json`; Super+Ctrl+Shift+R regenerates
the runtime config and reloads it, and Super+Ctrl+Shift+Q restarts wm (a new
build) without logging out; the apps with windows open again in their places, and the bar comes back. Matugen supplies wm and foot colors.
Agents use an independent wm seat; see `modules/wm/skills/misu-ai-seat`
(and `misu-ai-browser`, `misu-ai-editor` beside it).
