---
name: browser-eval
description: Measure how well agents get web tasks done with misu-ai-browser and its skill, by sending fixed tasks to parallel headless Claudes and scoring pass rate, time, tokens, cost and side effects. Use after changing misu-ai-browser, its skill or misu-web, to compare models, or to find where agents struggle.
---

# Browser eval

`test/browser-eval/` sends each task in `tasks.mjs` as a plain request to
fresh headless Claudes (`claude -p`), several at a time, against a local
site (`fixtures/`, served by `server.mjs`) that records what they submit.
A task passes only if the site got the right result; the agent's own
`RESULT:` line is compared with that, not trusted.

```sh
test/browser-eval/run.mjs                              # haiku, 10 default tasks, 2 runs each
test/browser-eval/run.mjs --model haiku,sonnet,opus    # one batch per model, in turn
test/browser-eval/run.mjs --model haiku,luna           # Claude Code's misu-web against Codex's
test/browser-eval/run.mjs --repeat 1 frame editor     # named tasks, once
test/browser-eval/run.mjs order login frame dialog signup  # optional smoke checks
test/browser-eval/run.mjs --model luna --toon paged   # require a TOON page read
test/browser-eval/run.mjs --model luna               # typed Luna via ChatGPT sign-in
test/browser-eval/run.mjs --score DIR                  # print a finished run again
node test/browser-eval/upload-check.mjs                # no model: misu-ai-browser upload's cases, ~15 s
```

Each task goes to the `misu-web` command (`modules/wm/bin/misu-web`), as a
caller's Bash call would in real use; its tokens, turns and cost come from
Claude's own report. `--subagent` runs the old way for comparison: a Haiku
session hands the task to a misu-web subagent built from the same prompt
(`modules/wm/skills/misu-web/prompt.md`, the skill preloaded) and only the
subagent counts. `--main-thread` runs that agent as the main session.
Measure and compare as `test/browser-eval/METRICS.md` sets out (two runs of
all 14 tasks × 2, `compare.mjs`, the cost index).
With `--subagent`, `EVAL_SKILL_FILE=FILE` puts another skill text in place
of misu-ai-browser's, to compare two (the command reads the checkout's: edit
it between batches). `--plain` runs a whole Claude Code with the skill
instead. `gpt-*` models (`luna` is `gpt-6-luna`, the
one comparable with haiku) run in Codex (`codex exec`) instead. Luna defaults to the typed browser worker using ChatGPT sign-in.
`--lean-parent` runs the previous Codex parent setup. `--main-thread` and `--toon` use
standalone Codex sessions with the installed role's instructions. Codex
reports tokens but no cost, so cost is its tokens at the API list prices in
`CODEX_PRICES` (models missing there show no cost), and `model s` is empty. Lean Luna scores workers separately and prints the
parent and combined usage below the worker scores.
Options: `--model` takes `fable`, `opus`, `sonnet`, `haiku` (pinned to full
model names in `run.mjs`; update `MODELS` there when new versions come, and
expect a break in the history) or full names; `-j` agents at a time
(default 9); `--timeout` minutes per agent (8).

Codex-only `--toon` requires a successful TOON snapshot as well as the
fixture outcome. It uses the pinned `@toon-format/cli` through npm and
reports format compliance separately.

Name all 14 fixtures for a full suite. Two repeats per fixture is the default.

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

Runs are noisy: compare pass rates over 3+ runs per task, not single runs.

Before changing misu-ai-browser, its skill or misu-web, read
`test/browser-eval/HANDOFF.md` (the state of the work and what's next) and
`FINDINGS.md` beside it (what earlier rounds measured, kept and dropped:
TOON output, brief output and others).

## Finding why

Each run's folder (`~/.cache/misu-browser-eval/<time>-<model>/<task>-<n>/`)
has `transcript.jsonl` (every step the agent took, stream-json),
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
