---
name: zed-eval
description: Measure how well agents work in their own Zed with misu-ai-zed and its skill, by sending fixed tasks to headless Claudes and scoring pass rate, turns, tokens, screenshots and side effects. Use after changing misu-ai-zed or the misu-ai-zed skill, or to find where agents struggle in Zed.
---

# Zed eval

`test/zed-eval/run.mjs` sends each task in `tasks.mjs` as a plain request
to the `misu-zed` command (its clean Haiku worker), run from a fresh copy
of `fixtures/` with a Zed instance of its own (`MISU_AI_ZED_DIR`), as a
caller's Bash call would. `--direct` instead gives the task to a whole
headless Claude Code (`claude -p`) that runs misu-ai-zed itself. A task passes only on what that Zed shows afterwards
(`misu-ai-zed state --json`) and the files on disk; the agent's `RESULT:`
line is compared with that, not trusted.

```sh
test/zed-eval/run.mjs                        # every task, 2 runs each through misu-zed (about 3 minutes, $0.01)
test/zed-eval/run.mjs --direct               # the same, Claude Code running misu-ai-zed itself ($0.07)
test/zed-eval/run.mjs --repeat 1 side-by-side
test/zed-eval/run.mjs --score DIR            # print a finished run again (after changing a check)
EVAL_CLEAN=1 test/zed-eval/run.mjs --direct  # clean harness: no connectors, CLAUDE.md, memory, git instructions
test/zed-eval/compare.mjs before=RUN after=RUN --tasks   # cost index, cache split, per task
```

Runs go one at a time: agents share seat 1's keyboard focus, so two at once
type into each other's Zed. Zed windows open on the AI workspace while it
runs. Results are in `~/.cache/misu-zed-eval/<time>-<model>/<task>-<n>/`
(`transcript.jsonl`, `state.json`, `files.json`, `zed-logs/`), with a
line per run in `history.jsonl` there. Measure a change with one full run
(9 tasks × 2), judged on `compare.mjs`'s cost index without the first
request's writes (that is the fresh session's own context, not the tool's).
Before changing misu-ai-zed or its skill, read `FINDINGS.md` and
`HAIKU-OPTIMIZATION.md` in `test/zed-eval/`.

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
