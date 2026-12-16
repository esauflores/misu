# Handoff: web agents on Misu

The goal: a web task handed to a web tool's `task "TASK"` passes reliably,
fast, at few tokens, and leaves nothing behind (tabs, dialogs, the user's
tabs touched). The tool is `misu-ai-browser`: the agent seat's own Brave,
which the user can watch and step into (sign-ins, bot checks pass). One
prompt serves every model (Haiku by default, `--model luna` in Codex).

Read `OPTIMIZATIONS.md` before changing it: what is in effect, every round
tried (kept or dropped, and why), and how to measure a change. Its speed
rounds are under "Speed rounds (2026-11-28)". Add each new round there.

## Where it stands (2026-12-02, Haiku, 18 tasks × 2)

36/36 passed, a median attempt of 8 s, $0.026 a run, no wrong RESULT lines
and no side effects.

A second tool, `misu-ai-browser-headless` (Obscura, a headless engine, in
code mode), was removed on 2026-12-14. On 2026-11-28 it was 2.5× faster
(7.4 s against 18 s), but by 2026-12-02 Brave matched it (8 s both), and
Obscura failed Cloudflare's bot check on real sites. Its rounds are in git
history, before that removal.

What made Brave fast (details and numbers in `OPTIMIZATIONS.md`): auto-wait
(50 ms quiet in place of 150–400 ms, short timers waited for, fixed sleeps
cut), page state read in parallel, the task closing its own tabs
in-process (click 1.43 → 0.93 s); downloads reported only to the tab that
started them (parallel agents were told of each other's downloads, in every
run of the day).

## The pieces

| File | What it is |
|---|---|
| `modules/wm/ai/misu-ai-browser` | The tool (Node, DevTools over the agent seat's Brave). Linked from the checkout, so edits are live. `MISU_BROWSER_TRACE=1` logs phases, sleeps and round trips per command. |
| `modules/wm/skills/misu-ai-browser/` | `SKILL.md` (the description and the section before the first heading are for callers; the rest is part of the task agent's system prompt), `task.md` (its role), `reference.md` (rare cases, `misu-ai-browser guide`). |
| `test/browser-eval/` | `run.mts` (runs, scores, compares), `tasks.mts` (18 tasks), `server.mts`, `fixtures/`, `browser-check.mts` (misu-ai-browser, no model). Usage in `.agents/skills/browser-eval/SKILL.md`. |

## Measuring

- Run one batch per model and browser configuration or variant, with two
  attempts per task. “Twice” refers to the attempts within the batch. The
  full suite is 18 tasks × 2 attempts, or 36 attempts per configuration.
  Run additional batches only when requested. Run the no-model check
  (`browser-check.mts`) before every eval.
- Cost rounds are judged on the cost index, speed rounds on the median
  attempt's seconds; the other is the guard, with the pass rate. A new kind
  of failure blocks a variant whatever it saves. Flat means revert, and the
  round still gets written down.
- Run timing comparisons under similar laptop conditions, including power
  mode and system load.
- The time split per attempt: transcript `result` (`duration_ms`,
  `duration_api_ms`), `commands.jsonl` `ms`, `run.json` `wall`.
- Eval runs use seat 1's Brave on the AI workspace: ask the user before
  running them.
- A correctness fix needs a case that fails on the old code (a check case,
  or a by-hand reproduction run against `git show HEAD:…`), then one batch
  per configuration to check for regressions.

## Working with this user

- Commit only after they've seen the result and asked, every time; propose
  the message first. Messages follow the log's style: what changed, then the
  measurement in parentheses.
- Report results as tables, measured faithfully (same tasks, same day).
- Reliability first, then speed; cost is already low.
- Keep the prompt general: a fix for one site or one model goes in the tool
  (a clearer error, a new command or API call), not the prompt. Haiku
  mostly ignores prompt rules; the tool's output and errors steer it.
- Prefer fewer files: merge into an existing one before adding another.
- GUI apps start only on seat 1 (`misu-ai-seat open`), never from your shell.

## Gotchas

- The agents' Brave profile is shared, and fixture servers take free ports:
  `server.mts` clears its origin's storage with the first page it serves,
  or a later run on the same port finds an earlier run's data.
- Scripts that run in the page are JavaScript template strings in the
  tools: a regex needs `\\s` there, or it matches the letter s.
- `pkill -f PATTERN` from a shell whose command line holds PATTERN kills that
  shell (exit 144): kill by PID. A fixture server started by hand needs its
  output folder to exist, or it dies at the first submission.
- In zsh, a task list in a variable is one word ("no such task"): write the
  names out, or use `${=T}`.
- Claude Code pre-parses Bash: an apostrophe in a single-quoted script is
  a "Parse error", and a heredoc with `{ "` is blocked as "expansion
  obfuscation".
- Haiku sometimes adds an `--as=` name nobody gave it; harmless. It may stop
  before a final "Place order" to ask, and report failed.

## Next

1. misu-ai-browser speed: the page open is the biggest piece the tool owns
   (2.7 s median, p90 8 s when Brave starts): a spare tab kept ready, and a
   daemon or persistent DevTools connection (node plus attach is 0.3 s a
   command). Starting `claude` during the open lost: the machine is
   CPU-bound.
2. Claude Code's own start (~2 s an attempt outside the model) is now
   the largest fixed cost.
3. Real sites, more of them (React apps, shadow DOM, consent banners,
   sign-ins): each failure a fixture task and, if the tool changes, a check
   case. A list whose titles are links (GitHub's issues) is worth a fixture.
4. Repetitive tasks (a dozen similar actions): none in the suite yet.
5. Suspected, unproven: misu-ai-browser's 60 ms file-chooser wait could miss a chooser under heavy load (the real
   file dialog would open); its page-visible `setTimeout` wrapper could be
   noticed by bot checks.
6. Luna's habits, fixed in the tool for both models: its `guide` call at the
   start of every task, and `--expect` on a final action whose text is
   already on the page.
