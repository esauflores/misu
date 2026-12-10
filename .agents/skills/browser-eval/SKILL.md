---
name: browser-eval
description: Measure how well agents get web tasks done with misu-ai-browser task, by sending fixed tasks to parallel task calls and scoring pass rate, time, tokens, cost and side effects. Use after changing misu-ai-browser, its skill or misu-web, to compare models, or to find where agents struggle.
---

# Browser eval

`test/browser-eval/` sends each task in `tasks.mjs` as a plain request to
`misu-ai-browser task`, several at a time, against a local
site (`fixtures/`, served by `server.mjs`) that records what they submit.
A task passes only if the site got the right result; the agent's own
`RESULT:` line is compared with that, not trusted.

```sh
test/browser-eval/run.mjs                              # haiku, 13 default tasks, 2 runs each
test/browser-eval/run.mjs --model haiku,sonnet,opus    # one batch per model, in turn
test/browser-eval/run.mjs --model haiku,luna           # the same task agent, in Claude and in Codex
test/browser-eval/run.mjs --tool headless              # the same tasks through misu-ai-browser-headless task
node test/browser-eval/headless-check.mjs              # no model: every task headless by a fixed script, ~40 s
test/browser-eval/run.mjs --repeat 1 frame editor     # named tasks, once
test/browser-eval/run.mjs order login frame dialog signup  # optional smoke checks
test/browser-eval/run.mjs --score DIR                  # print a finished run again
test/browser-eval/run.mjs --compare control=RUN variant=RUN --tasks  # variants side by side, cost index
node test/browser-eval/browser-check.mjs               # no model: upload, drag, print and pdf, ~30 s
```

Each task goes to `misu-ai-browser task` (`modules/wm/ai/misu-ai-browser`), as a
caller's Bash call would in real use: one prompt for every model, the
task's page opened first; its tokens, turns and cost come from the model's
own report. `gpt-*` models (`luna` is `gpt-6-luna`) run in Codex (`codex
exec`, the ChatGPT sign-in), which reports no cost: it is their tokens at the
API list prices in `CODEX_PRICES` (`test/eval.mjs`), and `model s` is empty. Measure and
compare as `test/browser-eval/OPTIMIZATIONS.md` (Measuring a change) sets
out. Run one batch per model and browser configuration or variant.
Options: `--model` takes `fable`, `opus`, `sonnet`, `haiku`, `luna` (pinned to full
model names in `test/eval.mjs`, shared by the three evals; update `MODELS` there when new versions come, and
expect a break in the history) or full names; `-j` agents at a time
(default 9); `--timeout` minutes per agent (8).

Name all 18 tasks for the full suite (the command is in `OPTIMIZATIONS.md`).
“Twice” means two attempts per task within one batch (`--repeat 2`, the
default), for 36 attempts per configuration. Run additional batches only
when requested.

Needs the session running (each agent gets a Brave window of its own; the
run moves the agent seat to an empty workspace, 9 first, and back after;
`EVAL_WORKSPACE=N` picks one, e.g. to watch) and `claude` (or `codex`, for gpt models) logged in. Run cost varies with the model and cache use.
Test on haiku (the default); other models only when comparing models,
and ask first.

## Reading the scores

Per task, medians over its runs: `pass` (runs passed), `secs` (wall time),
`model s` (waiting on the model), `tool s` (in browser commands), tokens in
(mostly cache reads) and out, turns, browser commands and failed ones, cost.
Notes flag runs whose `RESULT:` line was wrong and tabs left open. The
totals add side effects: the user's tabs changed (must be none), tabs left
open, system dialogs left on the seat, agent windows that took the user's
seat (must be none), `eval` writes to the page. Each run is compared with the
previous run of the same model (`~/.cache/misu-browser-eval/history.jsonl`).

Treat small differences between batches as inconclusive.

Before changing misu-ai-browser, its skill or its task agent, read
`test/browser-eval/HANDOFF.md` (the state of the work and what's next) and
`OPTIMIZATIONS.md` (what is in effect, and how to measure a change).

## Finding why

Each run's folder (`~/.cache/misu-browser-eval/<time>-<model>/<task>-<n>/`)
has `report.txt` (what the task command printed), `transcript.jsonl` (every step the agent took),
`commands.jsonl` (each browser command, its time and exit code),
`submissions.jsonl` (what the site received) and `stderr.txt`. For a failed
or slow run, read the commands first, then the transcript around the first
failed or repeated command.

## Adding a task

Add a page under `fixtures/` (submit results with a form or `fetch` to
`/submit/TASK`) and an entry to `tasks.mjs`: `prompt` (a plain request, with
SITE for the site's address) and `check(submissions)`. Cover something real
agents hit; make the check strict about extra actions (`subs.length === 1`)
where doing too much is a failure. Pages are served from `localhost`; a frame
from `127.0.0.1` on the same port is another site.
