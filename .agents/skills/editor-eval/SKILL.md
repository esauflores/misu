---
name: editor-eval
description: Measure how well agents work in their own Zed with misu-ai-editor task, by sending fixed tasks to task calls and scoring pass rate, turns, tokens, screenshots and side effects. Use after changing misu-ai-editor or the misu-ai-editor skill, or to find where agents struggle in Zed.
---

# Zed eval

`test/editor-eval/run.mjs` sends each task in `tasks.mjs` as a plain request
to `misu-ai-editor task` (one prompt for every model: Haiku in Claude,
`--model luna` in Codex), run from a fresh copy of `fixtures/` with a Zed
instance of its own (`MISU_AI_EDITOR_DIR`), as a caller's Bash call would.
A task passes only on what that Zed shows afterwards
(`misu-ai-editor state --json`) and the files on disk; the agent's `RESULT:`
line is compared with that, not trusted.

```sh
test/editor-eval/run.mjs                        # every task, 2 runs each through misu-ai-editor task (about 3 minutes, $0.01)
test/editor-eval/run.mjs --model luna           # the same in Codex (cost at API prices)
test/editor-eval/run.mjs --repeat 1 side-by-side
test/editor-eval/run.mjs --score DIR            # print a finished run again (after changing a check)
test/editor-eval/run.mjs --compare before=RUN after=RUN --tasks   # cost index, cache split, per task
```

Runs go one at a time: agents share seat 1's keyboard focus, so two at once
type into each other's Zed. Zed windows open on the AI workspace while it
runs. Results are in `~/.cache/misu-zed-eval/<time>-<model>/<task>-<n>/`
(`transcript.jsonl`, `state.json`, `files.json`, `zed-logs/`), with a
line per run in `history.jsonl` there. Measure a change as
`test/editor-eval/OPTIMIZATIONS.md` sets out; read it and `HANDOFF.md` there
before changing misu-ai-editor, its skill or its task agent.

Zed exits silently when its socket's path (in its data folder) passes 108
bytes, which is why each run's Zed data lives at the short
`~/.cache/misu-zed-eval/zed/<task>-<n>`; a run whose Zed never drew a window
is reported as not run, not as the agent's failure.

## Adding a task

Add an entry to `tasks.mjs`: `prompt` (a plain request; PROJ, OTHER and
UNTRUSTED become the projects' paths), optional `setup` (misu-ai-editor
arguments run first) and `check(state, files, run)`. Projects under the home
folder are trusted (the user trusts it); UNTRUSTED is in the temp folder.
Language servers may build a Rust project (`target/`, `Cargo.lock`): the
checks ignore those.
