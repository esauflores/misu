# What the Zed evals found (2026-11-25)

The Zed eval measures agents showing code in their own Zed with
`misu-ai-zed` and its skill (`.agents/skills/zed-eval/SKILL.md`). This file
records what was measured, what was kept and why, and what is still open.
`HAIKU-OPTIMIZATION.md` covers the round that ported the browser round's
work (`test/browser-eval/HAIKU-OPTIMIZATION.md`). Since then, `run.mjs`
hands each task to the `misu-zed` command by default; `--direct` is the
old way (a whole Claude Code running misu-ai-zed).
The separate [Luna optimization](LUNA-OPTIMIZATION.md) covers the
subscription-backed worker and the initial Zed state handoff.

## misu-zed (2026-11-25, 9 tasks × 2, two runs each)

| per run | direct | misu-zed | misu-zed, no Write or Glob |
|---|---:|---:|---:|
| passed | 18/18 | 18/18 | 18/18 |
| tokens in | 1.31M | 310k (−76.3%) | 285k (−78.2%) |
| cache writes | 269k | 28k | 31k |
| tokens out | 14k | 7k | 7k |
| turns | 60 | 50 | 50 |
| cost index | 510.8k | 99.8k (−80.5%) | 100.2k (−80.4%) |
| worst attempt | 217k | 34k | 29k |
| denied · wrong RESULT | 1.5 · 0.5 | 0 · 0 | 0 · 0 |

The misu-zed column measures four changes together: the worker, Zed's
state handed to it, shorter output, and the description and `--help` from
before. The transcripts show one misu-ai-zed command per task, no reopen
in second-window, and no denials. Dropping Write and Glob (0 uses in 36
attempts) cut tokens in by 8% but left the cost index flat. It was kept.

- **Spaced calls** (one every 6 minutes; table in
  `HAIKU-OPTIMIZATION.md`): misu-zed 36.5k over four tasks, against 31.0k
  back to back and 125.2k for the direct way.
- **The cache stamp must cover the whole prefix.** It was keyed on the
  model and prompt only. After the tools changed, no call wrote the new
  prefix to the 1-hour cache, and every spaced call wrote it again
  (45.6k). The key now covers everything sent but the task and the folder.
  misu-web has the same gap.

The sections below are the direct way.

## Measuring

- Measure the way `test/browser-eval/OPTIMIZATIONS.md` (Measuring a change) sets out, with two
  differences. The suite is all 9 tasks × 2 (`run.mjs`'s default), one run
  per change. Runs go one at a time, because agents share seat 1's
  keyboard focus, so a run takes about 4 minutes.
- Judge on the cost index: cache writes 1.25×, reads 0.1×, output 5×
  (`compare.mjs`). Reported cost isn't comparable: `claude -p` writes
  1-hour cache entries, which cost 2×.
- **Most of the cost is the harness.** Each attempt is a fresh
  `claude -p`. Its first request writes Claude Code's own context to the
  cache (the skills listing, reminders, the environment block with the
  attempt's own folder, and the task with them in one message): about 11.7k
  tokens, half the cost index. A caller's running session has already
  written that context, so it isn't misu-ai-zed's.
  `compare.mjs` prints the index without it ("without first writes"):
  compare tool and skill changes on that figure.
- The claude.ai connectors join some attempts and not others (6–11 of 27
  yesterday), which moves tokens. `EVAL_CLEAN=1` leaves them out, along
  with CLAUDE.md, auto-memory and git instructions. Compare only runs from
  the same harness.
- A task passes on what that Zed shows (`state --json`) and on the files,
  never on the agent's word. A wrong RESULT line is still worth reading:
  so far it has been the eval's permissions, not the tool.

## Baseline and the current state

Per attempt, default harness, Haiku 5.5:

| | 2026-11-24 (2 runs, 9 × 3) | 2026-11-25 (1 run, 9 × 2) |
|---|---:|---:|
| passed | 54/54 | 18/18 |
| tokens in | 70k | 76k |
| cache writes (first request) | 14.5k (11.5k) | 15.0k (11.7k) |
| tokens out | 730 | 826 |
| turns | 3.26 | 3.39 |
| misu-ai-zed commands | 1.22 | 1.33 |
| cost index | 27.3k | 29.0k |
| without first writes | 12.9k | 14.4k |
| wrong RESULT lines | 0 | 1 |

The second column comes after the changes below. It isn't a controlled
comparison: different days, 3 attempts per task against 2, and one run.
Its higher figures come from one attempt (review-2, below), not from the
changes.

## Kept, and why

- **`misu-ai-zed --help` (`-h`, `help`) prints its usage.** Before, the
  flag went to Zed with the other options, so one attempt in 54 spent two
  turns on it.
- **The skill's description names the wrappers.** "Each alone in its own
  call (no `cd`, `ls` or `echo $?` around it: chains need the user's
  approval). Each ends with an `ok:` receipt and exit 0." Before it, 7
  attempts in 54 wrapped the command (`ls DIR && misu-ai-zed …`,
  `cd … && …`, `…; echo "exit=$?"`), were denied, and ran it again.
  After it, none of 18 did. The untrusted task fell from 1.5 to 1.0
  commands per attempt.
- From the first rounds (2026-11-24, before this file): receipts (`ok: …`
  or what is missing and what to run), the description as the complete
  usage, `split`, `close` and `quit` as commands. Pass rate went from
  3/21 to 27/27, and screenshots from 36 a run to 0.

## Not fixed by the description

- **Reopening what is already open.** In second-window, both direct
  attempts open PROJ again before `-n OTHER`, although the task says it is
  open. The description's "what is open stays open, so open only what is
  new" didn't change it. misu-zed fixed it by handing the worker Zed's
  state before it starts.
- **Verifying a build.** review-2 ran `cargo check` three ways, was denied
  each time, and reported the task failed although it had passed.
  This is the eval's allowlist; in real use the caller has its own
  permissions. Leave it; don't add `cargo` to the allowlist to hide it.
  misu-zed's Bash runs only the `misu-ai-*` commands, and its prompt says
  so; no misu-zed attempt tried anything else.
- **The Skill tool**, 1 attempt in 18 (2 in 54 before): it loads the body
  for usage the description already gives. Rare enough to leave.

## Gotchas

- `pkill -f PATTERN` from an agent's shell also matches that shell, whose
  command line holds the pattern (exit 144). Stop an eval run by PID, and
  also kill its `claude -p` and its Zed (`--user-data-dir
  ~/.cache/misu-zed-eval/zed/<task>-<n>`).
- An interrupted run has no `summary.json`, and `compare.mjs` skips it.
