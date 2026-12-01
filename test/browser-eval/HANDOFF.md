# Handoff: web agents on Misu

The goal: a web task handed to a web tool's `task "TASK"` passes reliably,
fast, at few tokens, and leaves nothing behind (tabs, dialogs, the user's
tabs touched). There are two tools, one prompt each for every model (Haiku
by default, `--model luna` in Codex):

- `misu-ai-browser`: the agent seat's own Brave, which the user can watch
  and step into (sign-ins, bot checks pass).
- `misu-ai-browser-headless`: Obscura (headless, no window, no sign-ins
  kept), in code mode after Cloudflare's: the task agent's one tool is
  `run_script(code)`, a script against a typed page API.

Read `OPTIMIZATIONS.md` before changing either: what is in effect, every
round tried (kept or dropped, and why), and how to measure a change. The
headless tool's rounds are its last section; misu-ai-browser's speed rounds
are under "Speed rounds (2026-11-28)". Add each new round there.

## Where it stands (2026-11-28, Haiku, 18 tasks × 2, two runs each)

| | misu-ai-browser | headless |
|---|---:|---:|
| Passed | 36/36 | 35.5/36 |
| Median attempt | 18 s | 7.4 s |
| · model | 5.0 s | 3.6 s |
| · browser commands | 3.7 s | 0.85 s |
| · outside the agent (page open, `claude` start, close) | 5.3 s | 2.2 s |
| Cost index | 261k | 223k |
| Wrong RESULT lines, side effects | 0 | 0 |

Headless is 2.5× faster and 13–15% cheaper; it wins most where one API
call does several Brave steps (drag, sliders, print to PDF, file choosers,
confirms) and is behind only on long lists (feed, paged), which agents log
whole. On 8 real sites it matched Brave on 7; npm's Cloudflare bot check
stops it (stealth mode not used). So: headless for tasks nobody watches,
misu-ai-browser for sign-ins, bot checks and anything the user wants to see.

What got it there, in short (details and numbers in `OPTIMIZATIONS.md`):

- Headless: MCP `run_script` instead of Bash (fixed the apostrophe that
  broke single-quoted scripts, −11%); `dialog: "accept"` on the committing
  click; read-only fields listed and clicked instead of filled (calendar
  8 → 4 turns); numbers keyed by document (an old number after a load used
  to click another control); clicks answered by an alert stop the script;
  drop targets by their text and covering popups named; auto-wait (50 ms
  quiet plus retrying a missing target, browser time halved); shorter
  reports; `run_script` straight to the daemon.
- misu-ai-browser: auto-wait (50 ms quiet in place of 150–400 ms, short
  timers waited for, fixed sleeps cut), page state read in parallel, the
  task closing its own tabs in-process (click 1.43 → 0.93 s); downloads
  reported only to the tab that started them (parallel agents were told of
  each other's downloads, in every run of the day).

## The pieces

| File | What it is |
|---|---|
| `modules/wm/ai/misu-ai-browser` | The tool (Node, DevTools over the agent seat's Brave). Linked from the checkout, so edits are live. `MISU_BROWSER_TRACE=1` logs phases, sleeps and round trips per command. |
| `modules/wm/skills/misu-ai-browser/` | `SKILL.md` (the description and the section before the first heading are for callers; the rest is part of the task agent's system prompt), `task.md` (its role), `reference.md` (rare cases, `misu-ai-browser guide`). |
| `modules/wm/ai/misu-ai-browser-headless` | The headless tool: a daemon (in `$XDG_RUNTIME_DIR/misu-ai-browser-headless`) holds one Obscura page per agent; page shims for the engine's gaps; the `node --permission` sandbox; the MCP server (`__mcp`); `task`. `MISU_HEADLESS_MCP=0` gives the task agent Bash instead. |
| `modules/wm/skills/misu-ai-browser-headless/` | Its `SKILL.md` (the API as TypeScript declarations) and `task.md`. |
| `modules/apps/packages.txt` | `obscura-browser-bin` (AUR). |
| `test/browser-eval/` | `run.mjs` (runs, scores, compares; `--tool headless`), `tasks.mjs` (18 tasks), `server.mjs`, `fixtures/`, `browser-check.mjs` (misu-ai-browser, no model), `headless-check.mjs` (headless, no model: every task by a fixed script plus the tool's own cases, 24/24). Usage in `.agents/skills/browser-eval/SKILL.md`. |

## Measuring

- Run one batch per model and browser configuration or variant, with two
  attempts per task. “Twice” refers to the attempts within the batch. The
  full suite is 18 tasks × 2 attempts, or 36 attempts per configuration.
  Run additional batches only when requested. Run the no-model check
  (`browser-check.mjs` or `headless-check.mjs`) before every eval.
- Cost rounds are judged on the cost index, speed rounds on the median
  attempt's seconds; the other is the guard, with the pass rate. A new kind
  of failure blocks a variant whatever it saves. Flat means revert, and the
  round still gets written down.
- Run timing comparisons under similar laptop conditions, including power
  mode and system load.
- The time split per attempt: transcript `result` (`duration_ms`,
  `duration_api_ms`), `commands.jsonl` `ms`, `run.json` `wall`.
- misu-ai-browser eval runs use seat 1's Brave on the AI workspace: ask the
  user before running them (headless runs are fine).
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
  `server.mjs` clears its origin's storage with the first page it serves,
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
  obfuscation". Hence `run_script` for headless.
- After editing the headless tool, `misu-ai-browser-headless stop` (the
  daemon restarts on the new code only when no pages are open).
- Obscura's gaps (dialogs, drag and drop, pointermove, named form fields,
  Files over postMessage, load events' order, …) are listed in
  `OPTIMIZATIONS.md`; a new one gets a fixture case and a shim in the
  page script.
- Haiku sometimes adds an `--as=` name nobody gave it; harmless. It may stop
  before a final "Place order" to ask, and report failed (both tools).

## Next

1. misu-ai-browser speed: the page open is the biggest piece the tool owns
   (2.7 s median, p90 8 s when Brave starts): a spare tab kept ready, and a
   daemon or persistent DevTools connection (node plus attach is 0.3 s a
   command). Starting `claude` during the open lost: the machine is
   CPU-bound.
2. Both: Claude Code's own start (~2 s an attempt outside the model) is now
   the largest fixed cost.
3. Real sites, more of them (React apps, shadow DOM, consent banners,
   sign-ins): each failure a fixture task and, if the tool changes, a check
   case; or a rule for which tool takes the task. A list whose titles are
   links (GitHub's issues, headless round 5) is worth a fixture.
4. Repetitive tasks (a dozen similar actions), where code mode should save
   most: none in the suite yet.
5. Long lists: agents log `controls()` and rows as JSON, and a feed lists
   100 identical "Like" buttons; about 1% each, not measurable on this suite.
6. Suspected, unproven: headless now stops a script on a dismissed confirm,
   which may stop real sites' scripts more than intended; misu-ai-browser's
   60 ms file-chooser wait could miss a chooser under heavy load (the real
   file dialog would open); its page-visible `setTimeout` wrapper could be
   noticed by bot checks.
7. Luna's habits, fixed in the tool for both models: its `guide` call at the
   start of every task, and `--expect` on a final action whose text is
   already on the page.
