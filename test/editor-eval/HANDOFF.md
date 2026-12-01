# Handoff: Zed agents on Misu

The goal: a Zed task handed to `misu-ai-editor task "TASK"` passes reliably, at the
fewest tokens, and leaves no windows behind. One prompt serves every model:
Haiku by default, `--model luna` in Codex. Read `OPTIMIZATIONS.md` before
changing anything below; the browser's `HANDOFF.md` has the working
agreements with this user, which hold here too.

## The pieces

| File | What it is |
|---|---|
| `modules/wm/ai/misu-ai-editor` | The tool (bash): the agent seat's own Zed instance, its state from Zed's database, receipts. |
| `modules/wm/skills/misu-ai-editor/SKILL.md` | Its skill: the description and the section before the first heading are for callers; the rest is part of the task agent's system prompt. The description is the whole usage for direct callers. |
| `modules/wm/ai/misu-ai-editor-task.mjs` | `misu-ai-editor task`'s code: one clean `claude -p` or `codex exec` per task, Zed's state handed over, the cost printed. |
| `modules/wm/skills/misu-ai-editor/task.md` | The task agent's role, the first half of its system prompt. |
| `test/editor-eval/` | `run.mjs` (runs, scores and compares), `tasks.mjs` (9 tasks), `fixtures/`. Usage in `.agents/skills/editor-eval/SKILL.md`. |

## Gotchas

- Zed exits silently when its socket's path (in its data folder) passes
  108 bytes: each run's Zed data lives at `~/.cache/misu-zed-eval/zed/<task>-<n>`.
- Stop a run by PID, with its `claude -p` and its Zed (`--user-data-dir
  ~/.cache/misu-zed-eval/zed/<task>-<n>`): `pkill -f` from a shell whose
  command line holds the pattern kills that shell.
- An interrupted run has no `summary.json`; `--compare` skips it.

## Next

1. Real projects: larger repos, language servers slow to start, files with
   unsaved edits, the user's own trust prompts.
2. Finding and editing (show-def, edit-show, review) take a turn each for
   Grep, Read and Edit: a combined find-and-show would save one.
3. Quit: Luna once closed tabs instead of quitting; watch it in Luna runs.
