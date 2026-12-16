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

Speed after the 2026-11-28 rounds (below): a median attempt of 18 s
against 19–20 s for controls run between, the agent's browser commands
3.7 s an attempt (4.7 s), a click 0.9 s (1.4 s).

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

`browser-check.mts` checks the parts that reach outside the page, no model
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
  same output tokens either way (2026-11-25). The `--thinking disabled` flag
  (Claude Code 2.1.332, not in `--help`) does the same: a thinking block in
  each of 3 runs with Bash, and the same thinking blocks and seconds a turn
  in every eval. But its cost index was lower in all four task agents, one
  batch each, alternated (2026-12-02): browser −5.7%, headless −4.1%, editor
  −4.5%, seat −4.8%, with 2–5% fewer turns. Each is within the spread, but
  all point one way, so it is kept: `ai/task-agent.mts` (`noThinking`) adds it when
  this Claude Code takes it (a wrong value lists the ones it takes). The API
  accepts `thinking: {"type": "disabled"}` for Haiku 5.5, but only a task
  agent that calls the API itself could use it.
- Host-open as the caller's hook: it needs the user's `settings.json`.
- Luna's own version (a typed function with 7 actions, its own prompt,
  bounded scans, a checkout guard, TOON snapshots, a lean Codex parent):
  the same passes and cost as the general prompt, and it couldn't upload,
  drag or print.

## Measuring a change

**What to run.** Use the same suite on the same day. Run one batch per
model and browser configuration or variant, sequentially so they can share
Brave and the agent seat. “Twice” means two attempts per task within the
batch. With all 18 tasks, that is 36 attempts per configuration. Run
additional batches only when requested. Hold the tool and skill fixed
during each batch. Test on Haiku by default and use the requested model
for model comparisons.
```sh
test/browser-eval/run.mts order login frame overlay spa dialog download editor feed search wizard paged signup calendar upload print board dropzone
test/browser-eval/run.mts --compare control=RUN variant=RUN --tasks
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

**When a difference counts.** Look for transcript evidence of the intended
change, such as fewer recovery turns. Historical batches differed by 5–8%
in input tokens, so treat small differences as inconclusive.
A single failure is noise unless it is new in kind (a wrong item bought, a
wrong RESULT line); a new kind blocks the variant whatever it saves.
Anything else is flat: drop it, and add it to "Tried and dropped".

## Speed rounds (2026-11-28)

Judged on the median attempt's wall time (`secs`), with the pass rate and
cost index as guards, Haiku, two full runs per variant. The laptop ran
them on battery in power-saver (8 cores, load about 9 while 9 agents run),
so CPU contention moves everything: the morning's controls ran at 17.4 and
18.3 s, the ones interleaved with round 3 at 19.4 and 20.2 s.
`MISU_BROWSER_TRACE=1` adds each command's phases (marks), sleeps,
DevTools round trips by method and node's start to the command log, and
the task's own phases (open, agent's first event, result, exit, close) to
`LOG.task`.

**Where an attempt went** (control, medians): wall 17.4–18.3 s = the
model's API 5.0–5.2 s + the agent's browser commands 3.9–4.6 s (mean
5.4–6.6 s, ~3.5 commands) + the rest of Claude Code 1.2–1.3 s + outside
`claude` 4.8–5.2 s. Outside: the host-open 2.3 s (2.6 s from the task's
start; p90 7.6 s, the first wave of a run starting Brave: window 0.55 s,
navigate and load 1.0 s with a fixed 200 ms sleep and 150 ms polls, the
listing 0.7 s), Claude's start to its first event 1.2 s, the close 0.8 s
(`tabs` and `close-tab`, a process each). A click took 1.17 s: the
process and its attach 0.33 s (node 0.11 s), the page read before the
action 0.22 s (eight round trips in turn and a 150 ms sleep for frames
there were none of), the click 0.24 s (150 ms for a file chooser), the
settle 0.35 s (150 ms of DOM quiet at least, 400 ms when nothing reacted),
the report 0.13 s; 600 ms of it fixed sleeps (form 800 ms, upload 1.3 s).

1. **Dropped: Claude started while the page opens** (`--input-format
   stream-json`, the task on stdin once the page is in it): median attempt
   19.1 and 19.8 s against 17.4 and 18.3; cost index −1.1%. The agent's
   first event came 0.16 s after the open, so Claude's start was hidden,
   but the open slowed from 2.3 to 3.0 and 4.7 s: with the CPU busy, the
   two starts compete instead of overlapping (headless round 11 had found
   nothing to gain for the opposite reason, its open taking 0.25 s).
2. **Auto-wait, as headless round 10:** after an action the DOM need only
   be still for 50 ms (`MISU_BROWSER_QUIET`; it was 150 ms, and 400 ms when
   nothing reacted), on top of the waits for loads, requests and the
   page's short timers (≤1 s, counted by a `setTimeout` wrapper put in with
   the DOM observer: the search's 350 ms debounce, the toast 300 ms after a
   save, the SPA's render); 150 ms after a response for its feedback
   (was 400); the frame sleep only when the page has frames; a file
   chooser looked for 60 ms (was 150); loads polled every 50 ms, a
   navigation's fixed 200 ms replaced by its load event. Click 1.17 →
   0.93 s, the agent's commands 3.9–4.6 → 3.3–3.6 s an attempt; wall 18.4
   and 19.5 s (flat against the morning's controls, the host-open and
   Claude's start slower by as much); cost index −0.4%, 36/36 twice, no
   wrong clicks (failed commands 3 a run: sliders filled, Haiku's own).
   Kept with round 3.
3. **Kept: round 2 plus fewer round trips and an in-process close**
   (median attempt 18.3 and 17.9 s against 19.4 and 20.2 s for the
   controls run between them, in the order variant, control, variant,
   control; mean 19.2 against 21.6 s). The page's state before an action
   is read at once (`Promise.all`: tabs, URL, title, text, controls, last
   listing, frames; the download watch, `Network.enable`, the print stub);
   the tabs an action opened are read on the download watch's DevTools
   connection instead of a new one; a command no longer asks
   `/json/version` before `/json/list`; the task closes its tabs itself
   (its state file and `/json/close`) instead of starting `tabs` and
   `close-tab`. Split against those controls: the agent's commands 4.7 →
   3.7 s an attempt (mean 6.7 → 5.0 s; click 1.43 → 0.93 s, fill 1.65 →
   0.84 s, key 1.38 → 0.78 s, form 2.32 → 1.91 s, text 0.55 → 0.36 s), the
   close 0.8 → 0.2 s, outside `claude` 6.6 → 5.3 s; the host-open and the
   model unchanged (2.7 and 5.0 s). Cost index +1.9% (spreads 5% and 5%),
   −0.3% against the first control pair; 36/36 twice; failed commands 2 a
   run (sliders filled, a `run` step with several "Add to cart"), no wrong
   RESULT lines.

**Next.** The host-open is now the largest piece the tool owns (2.7 s
median, p90 8 s): a spare window or tab kept ready for the next task, the
listing built in the same process, fewer `misu-ai-browser` processes (a
daemon or a persistent DevTools connection, as headless round 13: node and
the attach are 0.3 s a command).

**Fixed: parallel agents told of each other's downloads.**
`Browser.downloadWillBegin` reaches every session, so in every run of the
day, controls included, 1–4 attempts of other tasks were told "downloaded
…/report-march.csv" from the download task. A command now reports only
downloads from its own tab's frames, or from a tab it opened (by the
event's `frameId`). By hand, one agent clicking during another's download:
told of it 3 times in 4 before, 0 in 4 after, the downloading agent getting
its own 4 in 4; `run.mts download dialog editor`: 6/6, the file only in the
download attempts.

## Brave slider reliability (2026-11-28)

Luna, alternating two control and two variant batches, with the browser,
fixtures and task prompt held constant. The variant added a single skill
example explaining how to convert the requested horizontal slider change
to a pixel offset from the value, range and track width reported by
`fill`, then read back the value before saving. The no-model Brave
preflight passed.

On `board`, six attempts per batch, the variant passed 12/12 against
4/12 for the control (1/6 and 3/6). Every variant attempt dragged 210 px
on the 300 px track. Every control attempt moved both cards, but eight
saved the wrong priority (five at 1, two at 5, one at 8). Median attempt
time fell from 25 s to 21 s. The cost index rose 12.5%. The harness
counted five versus 14 failed commands, including four versus 12
successful geometry probes whose `fill` command intentionally returns
a nonzero status for this slider. The remaining two variant errors
were a reversed `fill` argument order and an invalid `click --expect`
argument. No focused attempt misreported its outcome.

In the full suite, both versions passed 67/72. The variant improved
`board` from 2/4 to 4/4 and its median time from 23.5 s to 17.5 s.
Each variant `board` attempt used one geometry probe and one 210 px
drag. Full-suite batch wall time averaged 98 s versus 93 s and the cost
index rose from 327.5k to 362.1k (+10.6%). Incorrect outcome reports
rose from zero to five across `overlay`, `print`, `paged`, and
`calendar`. Both versions left no tabs or dialogs behind and had no
other reported side effects. The slider example improved this fixture,
while the full suite gave mixed results. The variant stayed isolated.

Run IDs (UTC, 2026-11-28). Focused controls 13-44-11 and 13-45-19,
variants 13-44-46 and 13-45-50. Full-suite controls 13-46-30 and
13-50-00, variants 13-48-20 and 13-51-42.

### Slider guidance in the tool response

Two isolated follow-ups, each with two interleaved six-attempt Luna
`board` batches per version. The Brave no-model preflight passed.

- **Dropped: suggest the calculated offset in the `fill` diagnostic.**
  Both versions passed 7/12. Batch wall time rose from 31 to 40 s and
  the cost index rose 8.1%. Agents could still guess an offset before
  calling `fill`. Control 13-56-18 and 13-57-39, variant 13-56-55 and
  13-58-12 (UTC, 2026-11-28).
- **Dropped: show current value and a `fill` hint in the slider listing,
  plus the calculated diagnostic.** Passes rose from 3/12 to 6/12, but
  the variant scored 0/6 and 6/6 in its two batches. It also reported
  success once with the wrong saved value. Logs show agents guessing
  offsets and sometimes dragging a different distance than the tool
  suggested. Control 13-59-09 and 14-00-26, variant 13-59-51 and
  14-01-02 (UTC, 2026-11-28).

### Verified slider action

The isolated prototype advertises `fill` beside horizontal custom
sliders, drags using the track and handle geometry, and reads back
`aria-valuenow` before returning success. The scripted Brave check
passed for ascending and descending values, both endpoints, a no-op,
and an out-of-range value that left the slider unchanged.

Luna alternated two control and two prototype batches. The focused
`board` probe improved from 4/12 to 11/12, with failed commands down
from five to one. The remaining prototype attempt set priority 7 but
did not submit. Mean batch wall time fell from 35 to 24 s and the cost
index fell 32.4%. Full-suite passes improved from 67/72 to 69/72 and
`board` from 2/4 to 4/4. The full-suite cost index fell 5.7%, average
batch wall time rose from 96 to 109 s, and incorrect reports fell from
two to one.

Haiku passed 72/72 with the verified slider action. On `board`, Haiku
averaged 3.8 turns versus 8.3 on its historical control, with all four
attempts passing on each. Kept the verified action and its browser check.
Haiku variant run IDs: 14-17-02 and 14-19-24 (UTC, 2026-11-28).

Run IDs (UTC, 2026-11-28). Focused controls 14-04-41 and 14-05-49,
prototype 14-05-22 and 14-06-27. Full-suite controls 14-07-01 and
14-10-22, prototype 14-08-41 and 14-12-11.

### General step-by-step navigation guidance

In a temporary copy, the Brave skill suggested calculating the direction
and number of steps for a repeating control, batching clicks by label
with `run`, and checking the destination. One Luna batch of two
`calendar` attempts per version passed 1/2 on each. Commands fell from
40 to 20 and batch wall time from 39 to 24 s, but neither revised attempt
used `run`. The probe did not establish a batching benefit. Each
version had an attempt that stopped at the disabled Monday.

The full-suite follow-up used one batch of 18 tasks × 2 attempts per
version. Both scored 33/36. Calendar improved from 1/2 to 2/2, again
without using `run`. Wall time fell from 106 to 97 s, but median attempt
time rose from 18 to 21 s, input tokens rose 9.4%, and the cost index
rose 34%. The variant stayed isolated. Focused control 14-39-10 and
variant 14-39-53. Full control 14-45-32 and variant 14-47-28
(UTC, 2026-11-28).

# misu-ai-browser-headless (removed 2026-12-14)

A second tool did the same tasks in Obscura (a headless engine: V8, no
Chromium), in code mode: the task agent's one tool, `run_script(code)`,
ran a script against a typed page API. On 2026-11-28 it was 2.5× faster
than Brave (a median attempt of 7.4 s against 18 s) and 13–15% cheaper.
After Brave's speed rounds, both took 8 s (2026-12-02), and Obscura failed
Cloudflare's bot check on npm, which Brave passes. So it went. Its rounds,
its shims for the engine's gaps and its check script are in git history,
before that removal.
