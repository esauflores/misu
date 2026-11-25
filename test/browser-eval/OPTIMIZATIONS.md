# misu-ai-browser task: what is in effect, and how to measure a change

`misu-ai-browser task "TASK"` hands a web task to a small clean agent: one
prompt for every model, `modules/wm/skills/misu-ai-browser/task.md` with the
skill from its first heading on (the part before it is for callers), in Claude
(Haiku, the default) or Codex (`--model luna`). This file says what makes it
cheap and reliable, why the tool works as it does, and how to measure a
change. Git history keeps the rounds that led here.

## Where it stands

One run of all 18 tasks × 2 each, through the same command, 2026-11-25:

| | Haiku | Luna |
|---|---:|---:|
| Passed | 36/36 | 31/36 |
| Median run | 17 s | 19 s |
| Median tokens in per run | 13k | 36k |
| Tokens in (cache reads) | 701k (89%) | 1.96M (81%) |
| Tokens out | 23k | 7k |
| Turns | 143 | 150 |
| Commands (failed) | 212 (7) | 194 (14) |
| Cost | $0.027 | $0.057 (API prices; the ChatGPT sign-in doesn't bill per token) |
| Worst attempt, tokens in | 74k | 173k |
| Wrong RESULT lines · tabs left | 0 · 0 | 4 · 0 |

Haiku is the default and the reference for every change. Luna's misses were
its own choices: the wrong mug after a correct `scan` of every page, a
calendar date past the first one available, a card dragged by guessed
coordinates. It also reads `guide` at the start of every task.

## The command

1. **The cache: one fixed prefix, read at 0.1×.** A cache read costs 0.1×,
   a write 1.25×, output 5×. The system prompt is the task agent's prompt and the
   skill, the same text on every call, so it is written once and read after.
2. **A clean session.** Its own `claude -p` (or `codex exec`) from an empty
   folder: no git status, no CLAUDE.md or AGENTS.md, no connectors'
   instructions, none of the user's hooks or memory. A shorter context also
   means less thinking.
3. **One permission set.** Claude's Bash runs only `misu-ai-browser`, the same
   whoever calls it. Codex's shell isn't limited the same way.
4. **Host-open.** It opens the task's first URL before the model starts and
   hands it the page (without the tab's ID line, which a model once took for
   a user's tab): the first turn acts.
5. **The cache's lifetime.** The first Claude call in an hour writes the
   prefix to the 1-hour cache (2×); the rest use the 5-minute cache and read
   it, so the prefix survives the gaps between real calls.
6. **Cleanup.** Its own tab set, closed when it ends but the tabs it kept
   (`misu-ai-browser keep`, a sign-in for the user).
7. **Low effort.** Thinking is most of the output, and output costs 5×.
8. **Files it can reach.** Files the task names and its downloads folder are
   opened to its shell (`--add-dir`), so uploads work from anywhere.
9. **Bash only.** No Read tool: a screenshot or file goes back as a path.

Together, 1–4 halved the cost index against the old misu-web subagent (the task agent's first form) at
the same pass rate.

It was the command misu-web, with a skill of its own for callers; merged
into the tool as `task`, with one skill, it costs the same (cost index
+1.4%, within the 3–5% spread; 36/36 twice, 2026-11-25).

## The tool

Most turns are saved in `misu-ai-browser` itself, for every model:

- **Actions report.** An action prints what changed and, when controls
  changed, those added (`+`) and gone (`-`) since the last listing (all of
  them when most changed); a page load prints its controls and text.
  Without it, agents took a `snapshot` after every step. The skill says the
  output is the page as it is now, and lists `drag`: with the diff, `snapshot`,
  `text` and `guide` calls 36 → 24 a run, `board` 82k → 39k tokens, cost
  index −7.5% (2026-11-25, two runs each; the diff alone fires rarely on
  the fixtures, so most of it is the wording).
- **Stable numbers.** On a page without frames a control keeps its number
  until the next page load, and so does one redrawn in its place (same role
  and label: a date picker's "Next month").
- **What agents write works.** `form 'Label=x'`, `form [3]=x`, `form 3`
  (=on), `click Page 2`, `open-tab`, a tab ID as the first argument,
  `scroll down 2000`, `fill … --submit=N`, `upload FILE TARGET`.
- **Errors say what to do next.** A covered click names the popup and its
  controls; a popup over a page's first listing is said first; `fill` on a
  slider gives its range and width and says to drag it; a file input says
  to use `upload`.
- **Outcomes, not timers.** An action waits for the page's feedback (a toast
  after a save), so a careful agent doesn't report a save as failed.
- **Fewer round trips.** `form` sets a whole form and submits; `run` does
  steps by label across page loads; `scan WORD --via` reads paged lists;
  `scroll-find` walks feeds; a small text download prints its lines.
- **What opens outside the page.** `upload` fills file inputs, file
  choosers and drop areas; `drag` moves cards and sliders; a page's Print is
  saved as a PDF instead of freezing the tab; dialogs are answered as they
  open.
- **A compact skill.** The essentials and safety rules are in the system
  prompt; the rest is behind `misu-ai-browser guide` (`reference.md`).

`browser-check.mjs` checks the parts that reach outside the page, no model
needed.

## Tried and dropped

- Skill examples for a radio plus Next in one `form`, and a named final
  click: +6% cost.
- A warm-up run before the parallel batch: the prefix was already cached.
- A worked example in the skill (two commands, `--dialog=accept` on the
  first decisive click, acting on each output): `dialog` and `search` lost a
  turn, others gained one; cost index +3.1%, beyond the 3% spread
  (2026-11-25, two runs each).
- Thinking off: Haiku keeps thinking while it uses tools whatever
  `MAX_THINKING_TOKENS=0` or `alwaysThinkingEnabled: false` say (they work
  on a call with no tools), and `--effort low` is Claude Code's lowest: the
  same output tokens either way (2026-11-25).
- Host-open as the caller's hook: it needs the user's `settings.json`.
- Luna's own version (a typed function with 7 actions, its own prompt,
  bounded scans, a checkout guard, TOON snapshots, a lean Codex parent):
  the same passes and cost as the general prompt, and it couldn't upload,
  drag or print.

## Measuring a change

**What to run.** A control and a variant on the same day, on the same
suite, one batch at a time (they share Brave and the agent seat), two full
runs each. Identical runs differ by 5–8% in tokens in, so one run against one
shows nothing smaller. One change per variant. Nothing the runs read may
change mid-batch: the tool and the skill are read live from the
checkout. Test on Haiku; Luna only when comparing models.

```sh
test/browser-eval/run.mjs order login frame overlay spa dialog download editor feed search wizard paged signup calendar upload print board dropzone
test/browser-eval/run.mjs --compare control=RUN,RUN variant=RUN,RUN --tasks
```

RUN is a run's folder under `~/.cache/misu-browser-eval/` or the start of
its name (its time). `--tasks` adds each task's tokens in, turns and passes.

| Metric | Why |
|---|---|
| Passed | Scored from what the fixture site received, never from the agent's word |
| Tokens in, cache reads and writes | Each turn re-reads the context |
| Tokens out | Mostly thinking |
| Turns, commands (failed) | The lever: each turn re-reads ~5k fixed tokens |
| **Cost index** | Tokens weighed as the API prices them (writes 1.25×, reads 0.1×, output 5×): **the number to judge on** |
| Cost (reported) | Claude's own; for Codex an estimate at API prices |
| Worst attempt, run-to-run spread | A loop hides in a total; the spread is the noise |
| Tabs left, wrong RESULT lines, side effects | Must stay 0 |

**When a difference counts.** The cost index moves by more than both
variants' spread, the same way in both runs, and the transcripts show the
mechanism (the turns it meant to remove are gone, none took their place).
A single failure is noise unless it is new in kind (a wrong item bought, a
wrong RESULT line); a new kind blocks the variant whatever it saves.
Anything else is flat: drop it, and add it to "Tried and dropped".
