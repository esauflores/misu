# Misu documentation

This folder is the reference for Misu. Each file covers one topic. Files
of one kind use the same headings, so `grep` finds them:

- module files: `## Purpose`, `## Packages`, `## Installs`, `## Services`,
  `## Uninstall`, `## Notes`;
- other files: one `##` heading for each subject.

In a module file's `## Installs` table, a short source path such as
`base/earlyoom` is under `modules/`. A path that starts with `wm/` alone is
the compositor's folder at the top of the checkout.

Search the folder before you read the code:

```sh
rg -n 'earlyoom' docs/              # a word
rg -n '^## Uninstall' docs/modules/ # the same section in every module
rg -n 'wm-config.json' docs/files.md
```

## Files

| File | Topic |
|---|---|
| [architecture.md](architecture.md) | How the parts connect: boot, login, session, wm, bar, palette |
| [install.md](install.md) | The installer: helpers, module order, prerequisites, dry run, root |
| [modules/](modules/) | One file for each module: what it installs and what its uninstall keeps |
| [seats.md](seats.md) | Seats, agent seats, the killswitch, and the `misu-ai-*` tools |
| [commands.md](commands.md) | Every `misu-*` command: what it does and who calls it |
| [keybindings.md](keybindings.md) | The session's key bindings |
| [files.md](files.md) | Runtime files: config links, state, system files, and who writes them |
| [testing.md](testing.md) | The checks, the evals and the KVM VM |
| [troubleshooting.md](troubleshooting.md) | Logs, restarts, rollbacks, and known problems |
| [glossary.md](glossary.md) | Misu's words: seat, rail, card, invisible mode, task agent |

## Other documents

These stay beside their code. This folder points to them and does not
copy them:

- `wm/README.md`: what the compositor does, its config file and `wm msg`.
- `wm/AGENTS.md`: how to work on wm: tests, design, source map, status.
- `modules/bar/README.md`: the bar's layout, plugins, IPC and config.
- `modules/wm/skills/*/SKILL.md`: how agents use the `misu-ai-*` tools.
- `.agents/skills/*/SKILL.md`: the repo's workflows (add a module, add a
  bar plugin, test in the VM, the evals).
- `test/*-eval/HANDOFF.md`, `OPTIMIZATIONS.md`: the state of each eval.

## Keep it true

- When you change a module, update its file in `modules/` in the same change.
- Write a fact once. Point to it from other places.
- Do not repeat what a file already says in one lookup (`packages.txt`,
  `--help`). Write the reason, the gotcha, and the link between parts.
