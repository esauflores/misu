# Agent notes

Misu is an Arch Linux rice: the wm compositor, a Quickshell bar and a matugen
palette. The checkout lives at `/opt/misu`: `install.sh` refuses to run from
elsewhere (`--dry-run` only warns). `install.sh` links config from the
checkout into `$HOME`, so edits under `modules/` are live wherever it is
installed.

## Conversation cues

Treat these phrases as intent signals, not as medical indicators:

- `wait`: stop tool use and implementation. Summarize the current state and discuss.
- `mmh`, `hmm`, or `what about`: discuss options. Do not change files yet.
- `I think`: treat the statement as tentative, not as approval.
- `maybe`: a soft request, not doubt. Do the suggested change when it is
  clear.
- `ok`, `yep`, `agree`, or `add it`: approve the last clear proposal.
- `nah` or `no`: reject the last proposal and continue the discussion.
- `research first`: research and report before making changes. Use
  `misu-ai-browser-headless task` for public pages without sign-in. Use
  `misu-ai-browser task` when sign-in or the user's visible browser is needed.
  Give the task a URL, goal, finish condition, and report format.

When a phrase conflicts with an explicit request, follow the explicit request.
Ask when the intended action remains unclear.

## Documentation

`docs/` is the reference: one topic per file, the same headings in each
module file. Search it before you read the code (`rg -n WORD docs/`), and
update it in the same change as the code. Start at `docs/README.md`.

| Question | File |
|---|---|
| How do boot, login, session, wm, bar and palette connect? | `docs/architecture.md` |
| How does the installer work; which helpers; which prerequisites? | `docs/install.md` |
| What does module X install, and what does its uninstall keep? | `docs/modules/<module>.md` |
| Seats, the killswitch, the `misu-ai-*` tools, task agents | `docs/seats.md` |
| What does a `misu-*` command do; who calls it? | `docs/commands.md` |
| Which key does what? | `docs/keybindings.md` |
| Where is a file at run time; who writes and reads it? | `docs/files.md` |
| Which check or eval to run; the KVM VM | `docs/testing.md` |
| Logs, restarts, rollbacks, known problems | `docs/troubleshooting.md` |

The compositor and the bar keep their own documents: `wm/README.md`,
`wm/AGENTS.md` and `modules/bar/README.md`.

## Layout

Everything installed belongs to a module in `modules/<name>/`. A module has:

- `packages.txt`;
- `install.sh`: installs those packages, links its user config, copies its
  root-owned files to `/etc`, `/usr/share` and `/opt`, and enables its
  services;
- `uninstall.sh`: undoes it.

The top-level `install.sh` sources the module scripts. It holds the helpers
(`run`, `as_user`, `link`, `unlink_ours`, `install_packages`,
`remove_packages`), bootstraps paru and runs the modules in order. A module
script run directly delegates to it.

```sh
sudo ./install.sh                        # every module
sudo ./install.sh bar theme              # just these
sudo modules/bar/install.sh              # same as ./install.sh bar
sudo ./uninstall.sh [--packages] [mod]   # --packages also removes their packages
./install.sh --dry-run [mod]             # prints every operation, no root needed
```

Modules, in install order:

- `base`: build tools, paru, network, Bluetooth, power, PipeWire, Quickshell,
  fonts, zram, ufw, earlyoom, timers.
- `intel`: Intel GPU drivers, firmware, microcode; the GPU's 300 MHz floor.
- `boot`: Limine, Snapper snapshots as boot entries, quiet boot, hibernation.
- `wm`: the compositor, the session, the `misu-*` commands and the agent
  skills.
- `greeter`: the Quickshell login screen under Cage on greetd.
- `bar`: the Quickshell bar (config name `misu`).
- `theme`: the matugen palette, GTK, Qt, cursor, wallpaper.
- `shell`: zsh, foot, starship, mise.
- `apps`: the applications, the AI CLIs, Hermes Agent, Archify and the
  workflow skills.
- `containers`: Docker and Compose behind ufw.
- `games`: Steam, GE-Proton, multilib.
- `android`: Waydroid with libhoudini.

When you add a package or an installed file, put it in its module's
`packages.txt` or `install.sh`, undo it in `uninstall.sh`, check both with
`--dry-run`, and update `docs/modules/<module>.md`.

## Seats

Seats are independent users of wm. Seat 0 is the user. Seats 1 to 5 are
agents', each on a workspace of its own. One killswitch in the bar pauses
every agent seat, and only a real click flips it. The `misu-ai-*` tools in
`modules/wm/ai/` drive the agent seats; their skills are in
`modules/wm/skills/`. Details: `docs/seats.md`.

## Skills

`.agents/skills/` holds the workflows: `add-module`, `add-bar-plugin`,
`test-in-vm`, `browser-eval`, `editor-eval`, `seat-eval`. `.claude/skills`
links to it, because Claude Code reads only that folder (Codex and Hermes
read `.agents/skills` natively).

## Rules

- VM testing is optional. Before you test a change, ask the user whether they
  want it tested in the VM (see `test-in-vm`) or on the host, their laptop.
  On the host:
  - check with `--dry-run` first;
  - apply only what changed (the files, or the one step, e.g. installing one
    policy file), not a whole module;
  - get root through `pkexec` (sudo needs a terminal password).
- Never commit or push until the user has verified the change and asked for
  it, every time. Earlier permission does not carry over to the next change.
- Keep every `install.sh` idempotent: they run again after changes.
- Write the scripts for one version, installed from zero: the current
  checkout on a new Arch system. Each `uninstall.sh` undoes only what its
  `install.sh` does now. When something leaves Misu, remove its steps from
  both scripts; clean the host by hand, once.
- After a bar change, run `test/bar-check.py`: scripted checks, headless,
  about two minutes; the running bar stays as it is. Optional: `--review`
  adds Haiku, which looks at each card's screenshot (about $0.01).
- Optional, after a wm or animation change: `test/fps-check.py` runs the
  animations in the live session (about two minutes, hands off). It fails a
  scenario that misses over 1% of its frames. `--workspace N` adds slides
  over your workspace N.
- Keep `docs/` true: a change to a module, a command, a binding or a state
  file updates its doc in the same change.
