# Testing

VM testing is optional. Before you test a change, ask the user: the VM
(`test-in-vm` skill) or the host, their laptop.

## On the host

1. Check the change with `./install.sh --dry-run <module>`.
2. Apply only what changed: the files, or the one step (for example, one
   policy file). Do not run a whole module.
3. Get root through `pkexec`. `sudo` needs a terminal password.

## Checks

| Check | When | What | Time |
|---|---|---|---|
| `./install.sh --dry-run [mod]` | any install or uninstall change | prints each operation; no root | seconds |
| `test/bar-check.py [--review] [out] [bar dir]` | after each bar change | a copy of the bar under a nested wm in headless cage, on its own D-Bus: clean log, workspace dots, each card builds and fits, popups expire; a screenshot of each card | about 2 min |
| `test/fps-check.py [--workspace N] [scenario…]` | optional, after a wm or animation change | animations in the live session (DRM only); fails a scenario that misses over 1% of its frames; hands off | about 2 min |
| `test/migration-check.py` | after a change to `misu-wm-config` or `misu-bar-mode` | config generation and seat isolation, no compositor | seconds |
| `test/portal-check.py` | in the VM, after a portal or capture change | portal source selection and a real PipeWire frame; `MISU_PORTAL_UI=1` uses the picker | short |
| `cargo test`, `cargo clippy`, `cargo fmt --check` in `wm/` | after each wm change | unit and e2e tests; see `wm/AGENTS.md` | minutes |

- `bar-check.py --review` adds `misu/work` through pi, which looks at each
  card's screenshot. Its flags fail the run.
- `fps-check.py` scenarios: `slides`, `terminals`, `columns`, `browser`,
  `vkcube`, `card`. It uses two empty workspaces and never the AI's or yours.
- `portal-check.py` builds `test/portal-capture.c` against libpipewire and
  libpng.

## Evals of the agent tools

Each eval sends fixed tasks to a tool's `task` agent and scores the result
from recorded side effects, not from what the agent says. Each has a skill
with the procedure.

| Eval | Tool | Skill | Runs in |
|---|---|---|---|
| `test/browser-eval/run.mts` | `misu-ai-browser` | `browser-eval` | `~/.cache/misu-browser-eval/` |
| `test/editor-eval/run.mts` | `misu-ai-editor` | `editor-eval` | `~/.cache/misu-zed-eval/` |
| `test/seat-eval/run.mts` | `misu-ai-seat` (GTK 4 fixture `fixtures/app.py`) | `seat-eval` | `~/.cache/misu-seat-eval/` |

The three runners share `test/eval.mts`: the models, the transcripts, the
score table, `--compare` and the history. Shared options: `--model M`
(a pi tier: `work`, the default, `plan` or `deep`; or a `provider/model` id),
`--repeat N`, `--score DIR`, `--compare NAME=RUN… NAME=RUN…`. Each run
appends a line to `history.jsonl`. The state of each eval is in its
`HANDOFF.md` and `OPTIMIZATIONS.md`.

## TypeScript, without a build step

The Node scripts (`test/*.mts`, `modules/wm/ai/*.mts`,
`modules/apps/zed/*.mts`) are TypeScript that Node runs directly, by
stripping the types. There is no build step. The root `package.json` only
marks the tree as ESM and names `typescript` and `@types/node` for `tsc`;
nothing imports it at run time. Use the `.mts` extension, not `.ts`: an
`.mts` file is ESM whatever the nearest `package.json` says, so top-level
`await` and `import.meta` always work. Keep the types erasable: no `enum`, no
parameter properties, no `namespace`. An import names the extension
(`import { x } from './eval.mts'`). An extensionless command (like
`misu-ai-browser`) stays plain JavaScript, because Node does not strip an
extensionless file.

`node --check FILE` checks the syntax. To check the types, run `tsc` from a
folder outside the repo, with `@types/node`, `strict` and
`erasableSyntaxOnly`: the last one fails the check if a type stops being
erasable.

## The KVM VM

`test/vm.sh` boots an Arch VM under KVM with virtio-gpu GL (wm needs it), in
an SDL window with app id `rice-vm` at the host's resolution. The checkout
is shared live over 9p (tag `rice`).

```sh
test/vm.sh                     # boot the disk; the first run downloads the ISO and boots it
test/vm.sh --iso               # boot the ISO again (reinstall or rescue)
test/vm.sh -display none       # extra args go to qemu; this runs it headless
RICE_VM_DIR=/tmp/x test/vm.sh  # throwaway VM
```

- The host needs `qemu-desktop`, `edk2-ovmf` and `socat`, and a writable
  `/dev/kvm`.
- The state is in `~/.cache/rice-vm` (`RICE_VM_DIR`): `arch.qcow2` (40G),
  the UEFI vars, the ISO and `qmp.sock`. To start again, delete
  `arch.qcow2`.
- Ctrl+Alt+G grabs the keyboard and pointer, so Super shortcuts reach the
  guest. Press it again to release them.
- Full screen comes from the host compositor: give app id `rice-vm` a
  full-screen window rule (in niri: `window-rule { match app-id="^rice-vm$";
  open-fullscreen true; }`).
- It blocks until the VM powers off. Start it detached, so the VM outlives
  an agent session: `setsid -f test/vm.sh >/dev/null 2>&1 </dev/null`. For
  the same reason, run long jobs in the guest as `systemd-run` units.

### First install (the user does this in the window)

In the ISO, run `archinstall` with these choices:

- the minimal profile;
- btrfs with subvolumes;
- systemd-boot;
- NetworkManager;
- a regular user in `wheel`;
- the user's timezone;
- the extra package `openssh`.

After the reboot, as that user:

```sh
sudo systemctl enable --now sshd
sudo mkdir -p /opt/misu
echo 'rice /opt/misu 9p trans=virtio,version=9p2000.L,nofail 0 0' | sudo tee -a /etc/fstab
sudo systemctl daemon-reload && sudo mount /opt/misu
cd /opt/misu && sudo ./install.sh
```

### Drive the guest from the host

SSH goes to `127.0.0.1:2222` as the guest user. If sshd is not up yet, ask
the user to log in. The `test-in-vm` skill sets up a key. A `Host` entry
in `~/.ssh/config` (HostName 127.0.0.1, Port 2222, User, IdentityFile)
shortens it to `ssh <alias>`. Commands in the
running session need its environment; import it from the user manager:

```sh
ssh -p 2222 <user>@127.0.0.1 'export $(systemctl --user show-environment | grep -E "^(WAYLAND_DISPLAY|WM_SOCK|DISPLAY)="); misu-wm-config >/dev/null; wm msg reload'
```

A screenshot over QMP needs a display without GL (`sdl,gl=on` answers "no
surface"). Start the VM with `test/vm.sh -display egl-headless`, or run
`grim` in the guest over SSH:

```sh
printf '%s\n' '{"execute":"qmp_capabilities"}' \
  '{"execute":"screendump","arguments":{"filename":"/tmp/vm.png","format":"png"}}' \
  | socat -t2 - UNIX-CONNECT:"${RICE_VM_DIR:-$HOME/.cache/rice-vm}/qmp.sock"
```

Keys go through the same socket:
`{"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"ret"}]}}`.
