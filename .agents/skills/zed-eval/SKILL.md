---
name: zed-eval
description: Measure how well agents work in their own Zed with misu-ai-zed and its skill, by sending fixed tasks to headless Claudes and scoring pass rate, turns, tokens, screenshots and side effects. Use after changing misu-ai-zed or the misu-ai-zed skill, or to find where agents struggle in Zed.
---

# Zed eval

`test/zed-eval/run.mjs` sends each task in `tasks.mjs` as a plain request
to a fresh headless Claude (`claude -p`, Haiku by default) working on a
fresh copy of `fixtures/` with a Zed instance of its own
(`MISU_AI_ZED_DIR`). A task passes only on what that Zed shows afterwards
(`misu-ai-zed state --json`) and the files on disk; the agent's `RESULT:`
line is compared with that, not trusted.

```sh
test/zed-eval/run.mjs                        # every task, 3 runs each (about 6 minutes, $0.10)
test/zed-eval/run.mjs --repeat 1 side-by-side
test/zed-eval/run.mjs --score DIR            # print a finished run again (after changing a check)
```

Runs go one at a time: agents share seat 1's keyboard focus, so two at once
type into each other's Zed. Zed windows open on the AI workspace while it
runs. Results are in `~/.cache/misu-zed-eval/<time>-<model>/<task>-<n>/`
(`transcript.jsonl`, `state.json`, `files.json`, `zed-logs/`), with a
line per run in `history.jsonl` there; compare pass rates over 3 runs per
task, since single runs are noisy.

Zed exits silently when its socket's path (in its data folder) passes 108
bytes, which is why each run's Zed data lives at the short
`~/.cache/misu-zed-eval/zed/<task>-<n>`; a run whose Zed never drew a window
is reported as not run, not as the agent's failure.

## Adding a task

Add an entry to `tasks.mjs`: `prompt` (a plain request; PROJ, OTHER and
UNTRUSTED become the projects' paths), optional `setup` (misu-ai-zed
arguments run first) and `check(state, files, run)`. Projects under the home
folder are trusted (the user trusts it); UNTRUSTED is in the temp folder.
Language servers may build a Rust project (`target/`, `Cargo.lock`): the
checks ignore those.
