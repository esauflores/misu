---
name: seat-eval
description: Measure how well agents work in GUI apps on their own seat with misu-ai-seat task, by sending fixed tasks to task calls and scoring pass rate, turns, tokens, screenshots and side effects. Use after changing misu-ai-seat, its view, or the misu-ai-seat skill, or to find where agents struggle in GUI apps.
---

# Seat eval

`test/seat-eval/run.mjs` opens each task's fixture window
(`fixtures/app.py TASK OUT`, GTK 4, which takes every seat's input) on
seat 1, then sends the task as a plain request to `misu-ai-seat task` (one
prompt for every model: Haiku in Claude, `--model luna` in Codex). A task
passes only on what the fixture recorded (`OUT/result.json`) or, for a
value to read, the agent's report; its `RESULT:` line is compared with
that, not trusted.

```sh
test/seat-eval/run.mjs                        # 8 tasks, 2 runs each (about 2 minutes, $0.015)
test/seat-eval/run.mjs --repeat 1 save-dialog
test/seat-eval/run.mjs --score DIR            # score a finished run again (after changing a check)
MISU_SEAT_EVAL_VARIANT=NAME test/seat-eval/run.mjs              # label a change being measured
test/seat-eval/run.mjs --compare before=RUN,RUN after=RUN,RUN --tasks   # cost index, per task
```

Runs go one at a time (agents share seat 1's focus); fixture windows open
on the AI workspace. Results are in `~/.cache/misu-seat-eval/<time>-<model>/`
(`<task>-<n>/transcript.jsonl`, `report.txt`, `result.json`), a line per run
in `history.jsonl`. Measure a change as the Zed eval does: two full runs
per variant, judged on the cost index against the run-to-run spread.

`misu-ai-seat view` reads the apps' accessibility bus: an app started while
that bus was down never joins it (`view` then says there is no tree), so
restart the app, or the bus first (`systemctl --user restart
at-spi-dbus-bus.service`) if `/run/user/$UID/at-spi/bus_0` is gone.

## What is in effect (2026-11-26)

Against screenshots (each a ~1.4k-token image, re-read every turn), with
32/32 passing throughout: `view` (the window as text, points to click)
cut the cost index 58%; then the file-dialog hint (type the path, Enter),
`list` as one line per window of the agent's own workspace, `key COMBO N`,
`scroll DX DY X Y` documented, "you can't read files" and "chain the steps
you're sure of with `&&`, ending in `view`" took it to −66% (392k → 135k,
183 → 84 turns a batch, spread 22% → 1%).

## Adding a task

Add a window to `fixtures/app.py` (a builder in `BUILD`, recording with
`record(...)`) and an entry to `tasks.mjs`: `prompt` (OUT becomes the
run's folder), `windows` when it opens more than one, and
`check(result, report, run)`.
