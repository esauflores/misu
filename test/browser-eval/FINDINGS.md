# What the browser evals found (2026-11-25)

Eight rounds of Haiku runs tuned `misu-ai-browser`, its skill and `misu-web`
(commits `808b5b2` onward). This is what was learned: how to measure,
what was kept and why, and what was tried and dropped, so it isn't tried
again without a new reason.

## Measuring

- Measure as real use: the default `run.mjs` mode hands each task to
  misu-web through the Agent tool and counts only the subagent, from its own
  transcript (`subagent.jsonl` in each run's folder, copied from Claude
  Code's `projects/<session>/subagents/`). The stream alone misses turns
  (the final report in 4–11 of 42 runs) and real output counts; runs scored
  before 2026-11-25 read low (`--score DIR` re-scores them from the saved
  transcripts). Runs before 2026-11-24 13:30 used `--main-thread` and don't
  compare at all.
- Two full runs per variant, averaged; identical runs differ by 5–8% in
  tokens in. Judge also by whether the change's mechanism shows in the
  transcripts (`commands.jsonl`, `subagent.jsonl`), not on one total.
  Wall time is noisy (network); compare tokens.
- "Tokens in" counts cache reads, which cost 0.1× (writes 1.25×, output 5×):
  the cost column weighs them. Tokens out are mostly thinking, about a third
  of the cost.
- A misu-web turn starts at about 5k fixed tokens (Claude Code's subagent
  base and Bash, the skill, prompt and task): about 78% of tokens in. Fewer
  turns is the lever; tool output carried in context is about 5%.
- Baseline at the end of round 8, full suite (14 tasks × 3): 42/42, about
  1.27–1.3M tokens in, 35k out, about 190 turns, $0.084, 0 tabs left,
  0 wrong RESULT lines.
- Optimize shared browser-tool changes against Haiku. The original Luna
  role read the full skill itself, guessed `--expect` text, and sometimes
  chose the wrong product or date. The Luna-specific rounds below measure
  changes to its harness and role.

## Kept, and why

- Actions print the current controls when controls changed (counting only
  visible controls: a picker hidden by CSS printed nothing). Without it,
  Haiku took a `snapshot` after every step.
- Stable numbers (round 7): on a page without frames a control keeps its
  number until the next page load, and so does one redrawn in its place
  (same role and label: a date picker's "Next month"); new controls take the
  next unused numbers. Failed commands 3 → 0 a run, tokens −2% (noise).
  By element alone it failed: the calendar redraws its picker, and every
  run's second `click 7` (Next month) hit "no control 7".
- Accepting what Haiku writes: `form 'Label=x'`, `form [3]=x`, `form 3`
  (=on), `click Page 2` (text), `open-tab`, a tab ID as first argument,
  `scroll down 2000`, `scroll bottom`, `fill … --submit=N` (it was silently
  ignored, and Haiku reported unsent forms as sent).
- A click on a covered target names the popup and its controls; a popup
  covering controls in a page's first listing is said first (`a popup "Join
  our club!" covers [1]-[5]: close it first ([6] "No thanks", …)`): the
  overlay task's failed click went from every run to none. Only the first
  listing: a date picker the agent opened is no popup to close.
- An action waits for feedback scheduled after a response (a toast 300 ms
  after a save) in every mode, not only `--brief`: without it a favorite's
  click printed only `ok`, and a careful Haiku reported the saved favorite
  as failed.
- A small text download prints its lines; a frame that loads a page prints
  its text (frames got a fresh script world: "Cannot find context" before).
- `scan` is suggested on paged pages and ends with the way to each view;
  `scroll-find` takes three screens a step.
- The compact skill (essentials, safety rules) with the rest behind
  `misu-ai-browser guide` (`reference.md`): 28% fewer tokens than the 9.8k
  skill. Its lines for the calling agent (give misu-web context, `--as`
  names) went to misu-agent-seat's skill (round 8, with no Read: −8%).
- misu-web's Stop hook (`misu-web-stop`, the agent's `hooks:`) closes the
  tabs it left open when it finishes, but those it marked with
  `misu-ai-browser keep` (a sign-in for the user to finish), and never
  blocks. misu-web's prompt says its tabs close by themselves. Turns spent
  only on `close-tab` 10–17 → 1–4 a run, −6% tokens with the popup note
  (round 7). Claude Code runs it from agent frontmatter and from `--agents`
  JSON; it closes only the `--as` sets the agent's transcript used.
- misu-web has Bash only: Read was used 0 times in 168 runs and cost 0.7k a
  turn. A screenshot or binary file goes back as a path for the caller.
- misu-web `effort: low`: tokens out −10%, cost −6%, no slips (round 8).
- Text output. Plain `[5] button "Buy"` lines are what the skill shows.

## Tried and dropped

| Idea | Result | Why it failed |
|---|---|---|
| TOON output for the control list | +8% tokens (3 runs each, alternating) | Table format differs from the skill's examples; more turns and failed commands. Tool output is ~1% of tokens anyway |
| JSON output for the control list | flat | Same reason; output size isn't the lever |
| 30 change lines instead of 20 | flat | Haiku chained `&& text` regardless |
| `--brief` output by default | +5%, more turns | Cut-off output costs extra `snapshot`/`text` turns |
| `text` answering "nothing new" right after a full output | never fired in 42 runs | Haiku's `&& text` follows page loads whose text was already cut or differs |
| misu-web prompt cut to role-only rules | 22 of 27 runs left their tab open | The skill's close line alone isn't followed; misu-web needs its own close rule (now: the hook closes) |
| "Put `--close-on-success` on each finishing action" | close-tab turns 14 → 1, tokens flat (2 runs) | Saved turns reappeared as extra steps |
| Reminder only after `form`/`--submit`/`--dialog` | +10%, a false "failed" | Lost the done cue on plain Buy clicks |
| A close reminder line after every action that loads a page or submits (`410b9aa`) | with a blocking Stop hook: flat (1541k/1480k with, 1550k/1398k without) | The hook is the guarantee; removed |
| A Stop hook that blocks the first stop while tabs are open | never had to block in 168 runs; agents still spent a turn closing | Replaced by the hook closing the tabs itself |
| Prompt lines "don't chain `text`/`snapshot` after an action" | mostly ignored (31 chained in one run) | Haiku rereads anyway; fix in tool output, not prompt |
| A frame header naming its own button (`its fields are sent with its own [6] "Save card"`) | wizard still sent the card with the page's Next in 6 of 6 runs | Haiku ignores it; clicking the frame's button for it is unsafe (it may be Pay) |

## In progress: `run` pipeline (round 9, not settled)

`misu-ai-browser run 'STEP' …`: steps by label across page loads, each
resolved on a fresh `snapshot --json`; `--by=WORDS` or `(by "X")` picks one
of several; a missing or ambiguous label stops with the page shown; numbers
allowed until a page load; one line per step, full output for the last.
In the skill (one example, a short rule) and the help.

- Try 1: +5% tokens in (1256k/1406k vs 1254k/1291k); 6 of 24 runs stopped,
  5 on spellings Haiku writes (`(by "X")`, numbers, a lone `--dialog=accept`).
- Try 2, those accepted: +7% (1330k/1387k), 29 runs, 1 stop; 41/42 twice,
  both `order` slips: a default-on checkbox left on (effort low?), and
  `1=Customer name=Grace Hopper` typed whole (now stripped, not yet run).
- Why it doesn't save yet: Haiku chains only labels it has seen (spa: 3–4
  `run` calls where 2 would do: guess `Orders`, stop only to read).
- Next: prompt it to guess the labels the task implies and stop only to
  read (skill example + misu-web line, worded positively); 2 runs. Drop
  `run` if still flat or worse.

## Round 10: ports from the Luna rounds, and the cache (14 tasks × 2)

Measured as `METRICS.md` sets out, two runs each, the same morning:
baseline `06-37-30`, `06-39-16`; host-open `06-41-02`, `06-42-46` (first
hook) and `06-48-48`, `06-50-29` (fixed); skill example + `--is`
`06-44-51`, `06-46-33`; skill inlined `06-52-20`, `06-54-06`.

| per run | baseline | host-open (fixed) | skill example + `--is` | skill in system prompt |
|---|---:|---:|---:|---:|
| passed | 27/28 | 28/28 | 27/28 | 28/28 |
| tokens in | 808k | 712k (−11.9%) | 891k (+10.3%) | 796k (−1.4%) |
| cache writes | 136k | 134k | 142k | 105k (−22.4%) |
| turns | 123 | 105.5 (−14.2%) | 130.5 (+6.1%) | 122.5 |
| cost | $0.057 | $0.055 (−2.1%) | $0.060 (+6.2%) | $0.051 (−9.3%) |
| worst attempt | 65k | 83k | 79k | 61k |
| spread | 2% | 2% | 1% | 3% |

- **Host-open** (`misu-web-open`, the caller's PreToolUse hook on the Agent
  tool, `EVAL_HOST_OPEN=1`): the hook opens the task's first URL and adds the
  page to misu-web's prompt. One turn fewer on most tasks, but cost
  −2%: the turn it removes is the cheapest (its context is cache reads at
  0.1×). The first version pasted `open`'s JSON line with the tab ID, and a
  Haiku took the ID for a user's tab (`--user-tab=ID` on every command);
  the hook now drops that line (0 uses after). calendar and spa still read
  worse (57k, 47k), with the same snapshot/`run` patterns as the baseline.
- **Skill example + `--is`** (dropped): radio + Next in one `form` was used
  in all wizard runs, and wizard still rose 53k → 58k. `--is` went on nearly
  every final click; in feed it refused the right Like twice (`--by=Needle`:
  a feed's Like rows carry no row text). The `--is/--by` flag stays in the
  tool, untaught, until `--by` reads the item's heading.
- **Where the cache misses** (a logging proxy on one misu-web call): the
  cached prefix is the Bash tool, the SDK line and misu-web's prompt (2,562
  tokens). Claude Code caches at the end of the system prompt and of the
  messages, and its first message is: git status (~0.5k, the checkout's,
  useless to a web agent), **the task**, the preloaded skill (~0.8k), then
  the environment block (~0.25k). All but the task are the same every call,
  yet all are written again, at 1.25×, as they sit around the task.
- **Skill in the system prompt** (`EVAL_SKILL_FILE`, misu-web's own prompt):
  first requests read 3,673 instead of 2,562 (25 of the first batch's 28,
  all 28 of the second), writes −22%, cost −9.3% with the same turns.
  `includeGitInstructions: false` removes the git status block (checked
  through the proxy), but it is a session setting, not misu-web's.
- A warm-up attempt (Luna round 4) isn't needed: the shared prefix was
  already cached in every first request; with the skill inlined only 3 of
  56 first requests found it cold.

- **Clean harness** (`EVAL_CLEAN=1`: agents start in an empty folder
  outside git, `--strict-mcp-config`), skill inlined, runs `07-01-01`,
  `07-02-34`: 27.5/28, 660k tokens in (−18.3%), writes 58k (−57%), tokens
  out −17%, turns 127, **cost $0.037 (−34% on the baseline, −28% on the
  skill inlined alone)**. The failure: a Haiku fetched the download with
  `curl` (refused by the allowlist) and gave up. So the user's setup (git
  status, the claude.ai connectors' instructions) costs misu-web about a
  quarter of its cost. No per-agent switch removes them in Claude Code
  2.1.330: `mcpServers: []` and `disallowedTools` on the connector's tools
  leave its instructions in; `omitGitStatus` exists but is set only for the
  built-in Explore and Plan agents and SDK custom prompts, not from an
  agent's file or `--agents`. Session-wide, `ENABLE_CLAUDEAI_MCP_SERVERS=false`
  or `--strict-mcp-config`, and `includeGitInstructions: false`, remove them.

- **misu-web as a command** (`modules/wm/bin/misu-web`, `run.mjs --runner`):
  one clean `claude -p` per task: `--system-prompt` is misu-web's prompt
  and the skill, `--tools Bash` allowed only for misu-ai-browser,
  `--strict-mcp-config`, `--setting-sources project` (none of the user's
  hooks), from an empty folder; host-open and tab cleanup built in; the
  first call in an hour writes the prefix to the 1-hour cache, the others
  use the 5-minute one. Runs `07-22-48`, `07-24-00`: 28/28 twice, 432k
  tokens in (−46.5% on the baseline), 95 turns, cost index 183k (−48.4%;
  −20% on the clean harness), worst attempt 38k, spread 0%. Reported cost
  $0.018 is Claude's own, not comparable with a subagent's share: judge
  on the index (`compare.mjs`).

- **Spaced calls** (one task every 6 minutes, frame, wizard, search,
  calendar; runs `07-25-18` to `07-45`): the command's cost index 32.4k
  against 65.1k for the subagent (skill inlined, the user's setup), all
  passed. The subagent's 5-minute cache expires between calls and its
  prefix is written again each time (23.8k written against 9.5k).

## Open ideas

From a research pass (2026-11-25); each needs measuring:

- Site workflow memory: after a success, keep the agent's own commands for
  the site (labels, never page text) and print them on `open`. Needs
  held-out sites to measure, as the fixtures repeat.
- A GET search form printed as a URL template (`goto host/search?q=WORD`).
- Thinking off entirely against `effort: low`.
- Closing idle tabs from the tool's guard process: catches Codex too, but can
  close a tab a user still needs (a pending sign-in); a backstop at most.

## Gotchas

- `claude --agent NAME` ignores the agent's `skills:`; a real subagent gets
  them preloaded. Starting from `/opt/misu` adds ~6k to a main session.
- The agents' Brave profile is shared, and fixture servers take free ports:
  an origin's localStorage survives into a later run on the same port (a
  draft already deleted). `server.mjs` clears its origin's storage with the
  first page it serves; cookies are per port and per server already.
- Scripts that run in the page are JavaScript template strings in the tool:
  a regex needs `\\s` there, or it matches the letter s.
- `pkill -f PATTERN` from a shell whose command line holds PATTERN kills that
  shell (exit 144); stop the fixture server with
  `kill $(pgrep -f "^node server.mjs PORT")`. A server started by hand needs
  its output folder to exist, or it dies at the first submission.
- Haiku sometimes adds `--as=misu-web`, a name nobody gave it; harmless alone.
- The user's claude.ai connectors (Claude Docs) put instructions in a
  subagent's context; agents note and ignore them.

## Luna experiments

Luna is a Codex comparison. Use the same fixture set and repeat count
for both variants, score from the submissions, and report the parent
and workers separately as well as combined. Track first-request input,
total input, cache reads and writes, output, wall time, command errors,
and tabs left before cleanup. Alternate two full runs per variant
before attributing a change in reliability or cost to an optimization.

| Round | Variant | Result |
|---|---|---|
| 1 | 42 standalone Codex sessions | 39/42, 4.39M input (3.79M cached), 123 s wall, 10 command errors, 8 tabs left, $0.104 estimated |
| 2 | One Codex parent, fresh Luna workers | 42/42, 4.60M worker input plus 1.73M parent input, 282 s wall, 16 command errors, 14 tabs left, $0.098 estimated combined |
| 3 | Short base prompt, trimmed discovery, inline browser quick start | On frame, dialog and wizard, 9/9 in both variants. First worker request 17.2k → 10.1k, worker input 965k → 656k, median fixture time 22 → 13 s, command errors 5 → 0, tabs left 2 → 0 |
| 4 | Lean role on all 42 attempts, Codex CLI 0.171.0 | 39/42, 3.67M worker input plus 1.57M parent input, 410 s wall, 17 s median fixture, 12 command errors, 6 tabs left, $0.105 estimated combined |
| 5 | Clarify the address argument in the quick start | Order, login and a search smoke retry passed 7/7, with zero command errors and no tabs left |

Haiku's first worker request was about 5.0k on a saved full run.
The larger Codex context is present before Luna reads the skill or opens
the browser. The lean worker's prompt also tells Luna to verify actual
feedback before closing, which targets the guessed or already-visible
`--expect` text behind all 16 command errors in round 2. Round 3 tested
these changes together, so it cannot attribute the gains to one flag.
Cache hits were lower in the lean smoke run. Do not infer a cost
improvement from gross input alone.

In round 4, the literal `URL` in the quick start leaked into browser
commands. An order attempt and a search attempt never submitted.
A catalog attempt bought the Blue mug instead of the Enamel mug.
There were zero `--expect` errors. The quick start now tells the agent
to use the actual address from the task, and the runner copies the prompt
files into the batch artifacts before dispatch.

### Round 6: Scripted mini queue

At three concurrent workers on frame, dialog and wizard (three repeats
each), a single Codex App Server started a fresh thread for each attempt.
The script filled each free slot immediately. It used the revised lean
browser instructions and the same fixture scorer as the parent control.

| Metric | Lean Codex parent | App Server mini queue |
|---|---:|---:|
| Fixture passes | 9/9 | 8/9 |
| Total wall time | 80 s | 61 s |
| Median fixture time | 12 s | 13 s |
| Worker input | 617k | 680k |
| Parent input | 230k | 0 |
| Total input | 847k | 680k |
| Estimated combined cost | $0.020 | $0.020 |
| Failed browser commands / tabs left | 0 / 0 | 0 / 0 |

One queue worker selected standard shipping and placed the order despite
the lower-priced pickup option. It reported success. This was a choice
error at checkout, with no browser command error. The prototype tracked
worker tabs but did not collect user-seat or portal side effects.
The gains came from eliminating model-driven dispatch. Worker input was
higher in this sample. The two runners also differ in thread type and
cache hits, so repeat the comparison before attributing a reliability
or cost effect to dispatch.

### Next rounds

1. **Establish the revised lean baseline.** Run the full 14 × 3 suite twice.
   Compare with a matched control and inspect failures and cleanup before
   changing the prompt again. Record the Codex CLI version and cache use.
2. **Isolate context and prompt changes.** Keep the lean settings and
   restore the original role for one variant. In a second comparison,
   hold the quick start fixed and restore the stock base instructions or
   discovery settings one at a time. Measure first-request tokens even
   when the agents take different action paths. See the
   [Codex configuration reference](https://learn.chatgpt.com/docs/config-file/config-reference)
   and [prompt caching guide](https://developers.openai.com/api/docs/guides/prompt-caching).
3. **Validate scripted dispatch at suite scale.** Add seat and portal checks
   to the App Server prototype. On the full suite, compare the same
   concurrency in both runners, then vary queue depth (3, 6, 9). Track
   wall time, worker input and cache use, and compare checkout review
   failures. Keep independent threads and tabs at every queue depth.
   See the [Codex App Server reference](https://learn.chatgpt.com/docs/app-server).
4. **Measure a dedicated browser worker.** Give Luna one typed browser
   function through Responses, with the existing fixture scorer and
   isolated browser state. Treat this as a separate harness. If request
   count still dominates, try composing only already-known browser steps
   and compare confirmation failures and repeated submissions. See
   [function calling](https://developers.openai.com/api/docs/guides/function-calling)
   and [programmatic tool calling](https://developers.openai.com/api/docs/guides/tools-programmatic-tool-calling).

### Research: a browser-specific Luna worker

The mini queue removed dispatch calls, but each fresh Codex worker still
started at about 10k input tokens. The next architecture comparison
should keep the Misu browser and replace the general-purpose worker loop.

| Implementation | What to borrow or test |
|---|---|
| [OpenAI Responses browser tools](https://developers.openai.com/api/docs/guides/tools-computer-use) | Client-owned driver and permissions. Start with one small function schema backed by the existing browser verbs. The application binds the seat, tab namespace, and cleanup. Compare first-request and total token usage against lean Codex. |
| [Playwright MCP](https://github.com/microsoft/playwright-mcp) | Accessibility refs, scoped snapshot search, and browser operations with typed arguments. Misu already has refs and targeted snapshots. Test typed arguments and explicit action outcomes before changing the browser driver or snapshot format. |
| [Stagehand](https://docs.stagehand.dev/v3/basics/observe) | Separate discovery from execution and validate the proposed action before applying it. Try named review and commit steps for checkout. Cache known action sequences only after testing replay against held-out pages. |
| [Browser Use](https://github.com/browser-use/browser-use) | An existing browser-native agent loop to benchmark, with custom actions and accessibility-tree operation. Run on fixture data in a separate browser environment first. Evaluate Misu seat and tab semantics independently before considering a driver swap. |
| [BrowserGym / AgentLab](https://github.com/ServiceNow/BrowserGym) | Add held-out task families to measure generalization. Keep Misu fixture submissions and desktop side-effect checks for integration scoring. |

Proposed rounds:

1. Compare lean Codex and a direct [GPT-6 Luna Responses
   worker](https://developers.openai.com/api/docs/models/gpt-6-luna) on
   the same fixtures and concurrency. Keep existing browser actions and
   comparable observation text so the first round measures the runtime
   and typed interface. Track request count, cache reads, input, output,
   confirmation errors, cleanups, latency and externally scored success.
2. Give actions a structured receipt for whether an action ran, whether
   the page changed, and what feedback was observed. Reject stale or
   ambiguous references before acting. A missing feedback string after
   execution should be reportable separately from a rejected action.
   Test review separately: checkout should compare all observed eligible
   options and verify the selected option before committing. If prices
   and eligibility are structured, rank them in code. For ambiguous
   eligibility, try a fixed-choice [Luna Decisions
   call](https://developers.openai.com/api/docs/guides/decisions) on a
   compact option list. Measure false accepts and rejects as well as cost.
3. Compare deterministic batching for form fills and read-only collection
   against single actions. Keep final submissions separate. Test on
   changed navigation labels, alternate prices, similar item names, and
   forms with defaults. If request count still dominates, compare
   [programmatic tool
   calling](https://developers.openai.com/api/docs/guides/tools-programmatic-tool-calling)
   on read-heavy tasks.

These are research proposals. Published results for these systems use
different models, task sets or browser environments and do not establish
a token or reliability gain on Misu.

### Round 7: Direct Responses integration smoke test

The initial direct Responses prototype exposed one typed browser
function. A local API stub ran the real frame and dialog fixtures
end to end: 2/2, zero browser command errors and zero leftover tabs.
The stub's usage was synthetic. The user confirmed the experiment should
use the ChatGPT subscription, so the public API-key mode was replaced.

### Round 8: Typed browser calls on the ChatGPT subscription

`--model luna --browser-worker` uses experimental
[Codex App Server dynamic tools](https://learn.chatgpt.com/docs/app-server)
with the existing Codex sign-in. One process dispatches fresh threads.
The fixture runner binds every browser action to its own tab namespace
and validates arguments before invoking the existing browser CLI.
Shell tools, multi-agent tools, apps, and plugins are disabled for this
worker. Keep the code-mode host enabled: disabling it in the first
probe prevented dynamic calls from reaching the client.

At concurrency 3, frame, dialog, and wizard passed 9/9 using the
subscription worker, with zero failed browser commands, leftover tabs,
portal dialogs, or user-seat activations. Versus the lean parent on
the same nine attempts, the worker used 668k input and 57 s wall versus
847k total input and 80 s wall. Worker-only input rose from 617k.
Median first-request input stayed around 10k. No API key was used.

### Rounds 9–10: Context and tool-call reductions

Same subscription-backed worker, three repeats each of frame, dialog, and
wizard, three concurrent attempts, Codex CLI 0.171.0.

| Variant | First-request input, median | Total input | Browser commands | Passes | Wall |
|---|---:|---:|---:|---:|---:|
| Typed worker baseline | 9,841 | 668,025 | 54 | 9/9 | 57 s |
| No local environment | 9,701 | 677,002 | 56 | 9/9 | 50 s |
| Short action hints | 9920 | 562k | 44 | 8/9 | 59 s |

The no-environment variant uses `EVAL_BROWSER_NO_ENV=1`, setting the
experimental `environments: []` field accepted by the
[Codex thread protocol](https://github.com/openai/codex/blob/main/codex-rs/app-server-protocol/src/protocol/v2/thread.rs).
It removed 140 tokens from the first request and increased overall input
in this sample. It is available for comparison.

`EVAL_BROWSER_ACTION_HINTS=1` encourages use of the latest action result,
setting a radio and submitting Next in one form call, and supplying
confirmation on the first click when it is expected. Median wizard
commands fell from 10 to 7. One worker submitted standard delivery when
cheaper pickup was available and reported success. Keep the hint variant
opt-in until checkout review preserves correctness on repeated runs.

Follow-up priorities:

1. **Move cleanup into the worker host.** Every baseline attempt used
   one model call to close its tab. The runner already owns those tabs.
   Test host cleanup on completion and interruption and measure cleanup
   failures independently of the agent's result. Preserve explicit
   handoff semantics for user sign-in in any production adaptation.
2. **Use a firmer review boundary.** Keep batched form actions when the
   controls are known. Before final submission, verify the selected option
   against the observed eligible choices. Return separate action and
   confirmation evidence, following the separation between
   [Playwright actionability and assertions](https://playwright.dev/docs/actionability)
   and [Stagehand's action results](https://docs.stagehand.dev/v3/basics/act).
   Repeat on altered catalog and checkout options to catch a benchmark-specific rule.
3. **Isolate the hints.** Run the receipt-reuse hint alone, then the
   confirmation hint alone. The combined run shows a request reduction,
   but it cannot attribute reliability to a single hint.

### Research follow-up: lifecycle and checkout review

- **Lifecycle.** [Playwright's BrowserContext](https://playwright.dev/docs/api/class-browsercontext#browser-context-close)
  makes the owner close all pages in its own context. In Misu the equivalent
  boundary is the per-attempt tab namespace, since the browser is shared.
  The eval runner already closes tabs in a finally block. Remove the
  model's routine close action in a variant and verify what remains after
  host cleanup. Report how many tabs the host closed separately from
  cleanup failures. In the nine-run typed baseline every worker made one
  close call, so removing it could save roughly nine requests, or about
  90k input tokens at 10k per request. This is a projection.
- **Interruptions.** Use [App Server turn interruption](https://learn.chatgpt.com/docs/app-server#interrupt-a-turn)
  and its terminal event to stop additional actions before cleanup.
  Exercise normal completion, timeout with a browser action in flight,
  and two concurrent attempts where one ends early. A real user handoff
  should preserve a tab explicitly marked kept, matching the Haiku Stop
  hook's behavior.
- **Review.** [Stagehand extraction](https://docs.stagehand.dev/v3/basics/extract)
  shows how to extract product and price evidence into a schema.
  Compare a structured list of observed eligible choices in code when
  price and eligibility are clear. Before the irreversible click, check
  that the latest review page still identifies the chosen option and
  amount. If evidence is incomplete or changed, return it for inspection
  without clicking. For generic pages, test duplicate labels, sale
  prices, unavailable pickup, and a price change between selection and
  review. Keep post-submit outcome evidence separate, so missing feedback
  cannot trigger an automatic second submit.

### Rounds 11–14: Host cleanup, checkout guard, and text tools

Same subscription-backed frame, dialog, and wizard suite, nine attempts
at concurrency three. Haiku continues to receive plain CLI text. The
typed Luna baseline uses structured tool arguments and returns the same
CLI text in a JSON `stdout` field. No variant switches the page snapshot
itself to JSON or TOON.

| Variant | Passes | Input | Browser commands (failed) | Wall |
|---|---:|---:|---:|---:|
| Typed baseline | 9/9 | 668k | 54 (0) | 57 s |
| Host cleanup | 9/9 | 558k | 44 (1) | 48 s |
| Action hints + checkout review | 9/9 | 536k | 45 (1) | 50 s |
| Plain result text, typed arguments | 9/9 | 702k | 57 (0) | 55 s |
| Text command arguments and plain results | 9/9 | 685k | 57 (0) | 59 s |

- Host cleanup removed the model close action. The host
  closed nine tabs with zero remaining. A separate forced-timeout pair
  stopped both concurrent turns and closed both tabs with zero remaining.
  The single live command error was a radio set to off, which the tool
  rejected and the agent recovered from.
- `EVAL_BROWSER_CHECKOUT_REVIEW=1` is a wizard-fixture-only guard. It
  compares the latest visible review amount with observed eligible
  shipping prices before the known final control is clicked. It checked
  all three live wizard submissions, and none needed blocking. Standalone
  assertions covered wrong or changed prices, unavailable pickup, and
  missing review evidence. The guard relies on this fixture's visible
  labels and does not yet generalize to unfamiliar checkout pages.
- `EVAL_BROWSER_TEXT_OUTPUT=1` sends the same browser output as plain
  text through App Server. `EVAL_BROWSER_TEXT_ARGS=1` uses one command
  string inside the required tool envelope. The host parses allowlisted
  verbs and runs the same argument checks without a shell. Neither
  presentation reduced input in this sample. Keep the control and each
  variant separate in history.

### Saved subscription-worker configuration

Typed arguments, wrapped text observations, and host-managed tab cleanup
are now the defaults for `--browser-worker`. The first full 42-attempt
run at concurrency 9 scored 41/42, with 2.41M input tokens, 100 s wall,
and zero command errors. The host closed all 42 tabs with zero remaining.
One catalog attempt bought the Sieve and correctly reported the failure.
The text presentation variants and checkout guard remain opt-in.

### Full-suite comparison and next reductions

Compare the round-8 Haiku baseline (`2026-11-24T18-05-11`) and saved
subscription Luna worker (`2026-11-24T19-58-21`) at 14 tasks × 3.
Haiku scored 42/42 in 138 s with 1,290,626 input and 35,997 output.
Luna scored 41/42 in 100 s with 2,409,738 input and 7,980 output.
Median first-request input was approximately 5,021 vs 9,847. The
harness reports $0.085 for Haiku (subagent share of reported Claude
cost) and $0.059 for Luna (rate-card estimate with cached input).
Luna used the ChatGPT subscription. These are not subscription invoices
or a comparison of whole-session charges.

- **Improve action results on pages that prompt rereads.** The saved
  Luna run made 20 explicit snapshot calls. Calendar accounted for six,
  wizard four, order three. Review their command traces to distinguish
  missing controls from verification reads. Try returning the necessary
  controls with the action only when the previous result lacks them.
  Avoid a general increase in snapshot size. At around 10k input per
  request, ten eliminated model requests would save roughly 100k input
  in this suite if behavior otherwise stays the same.
- **Ground the final click in the displayed item.** The catalog miss
  followed navigation and a fresh snapshot, then an incorrect numbered
  control. Try a final action that requires the observed product name
  as well as the control number and rejects the action when those
  disagree in the current observation. Test close names and pagination.
  Keep this independent of any attempt to save requests.
- **Try typed batching only for known steps.** Compare existing form
  batching with a bounded list of already-grounded operations, stopping
  on changed controls or missing feedback. Keep discovery and final
  purchase decisions separate. Previous Haiku label pipelines did not
  save input, so do not assume a generalized pipeline helps. OpenAI's
  [cost optimization guide](https://developers.openai.com/api/docs/guides/cost-optimization)
  prioritizes reducing requests. Its
  [prompt caching guide](https://developers.openai.com/api/docs/guides/prompt-caching)
  explains why stable tool definitions help cache reuse even when gross
  input stays the same.

### Model-specific prompt experiments

The saved control for Haiku is the existing Bash role and preloaded
browser skill. Luna's control is the typed App Server browser worker
with host-managed cleanup. These prompt additions were tested separately. The selector was later
removed in favor of one prompt per model.

| Variant | Haiku focus | Luna focus |
|---|---|---|
| `reuse-feedback` | Reuse CLI action output and use the skill's targeted snapshot when a needed control is absent | Treat tool receipts as the current observation and reread only for a specific missing detail |
| `grounded-action` | Match the exact item and button after navigation. Use actual feedback when a success string is unknown | Rebind the final control to the observed item and compare the review amount before purchasing |

Measure `reuse-feedback` over matched fixture attempts. Track the
explicit snapshot count and pass rate to distinguish a shorter path
from skipped verification. Test `grounded-action` separately on
catalog, drafts, and checkout, where errors involved the final selection.
The archived runs retain the prompt addition and its content revision.

First Luna `reuse-feedback` run (frame, dialog, wizard × 3): 9/9,
535,257 input, 1,896 output, 42 commands, two explicit snapshots,
and 55 s wall. The matched saved host-cleanup control was 9/9,
557,514 input, 44 commands, five explicit snapshots, and 48 s wall.
The lower snapshot count is consistent with the prompt's purpose.
Repeat before adopting it because this is one sample and wall increased.

The first `grounded-action` smoke used one attempt each of dialog,
wizard, and paged. Haiku passed 3/3. Luna passed 2/3 and reported success
after buying the wrong catalog item. Prompt-only grounding has not
resolved the catalog failure in this sample. Keep the typed control
and exact observed-label check as a separate tool-level experiment.

The temporary prompt selector was removed. Haiku uses the existing
`misu-web.md` role and preloaded skill. Luna uses the saved subscription
worker prompt in `luna-browser.md`. Select either with `--model`.

### Luna prompt round 1: Reuse the latest action result

One full suite per experiment, 14 fixtures × 3 at concurrency 9.
The only change was a prompt instruction to use the latest action's
controls or confirmation and take a new snapshot only for a specific
missing detail.

| Prompt | Passes | Input tokens | Output tokens | Estimated cost | Wall | Explicit snapshots |
|---|---:|---:|---:|---:|---:|---:|
| Saved control | 41/42 | 2,409,738 | 7,980 | $0.059 | 100 s | 20 |
| Round 1 | 39/42 | 2,381,455 | 8,163 | $0.048 | 96 s | 16 |

The prompt reduced snapshots by four but gross input by only 1.2%.
Cache hits rose from 2.07M to 2.15M, which explains most of the
estimated cost difference. Two agents clicked Delete without accepting
the confirmation. A third bought Big mug and reported success.
The earlier prompt was restored after the round. The experimental
prompt is archived alongside the round's summary.

#### Where Luna input goes

In the saved full suite, calendar used 388,486 input tokens, checkout
333,146, and SPA 216,429. Together those nine attempts used 39% of
all input. Calendar spent calls opening and navigating the picker
and rereading it. All three checkout attempts selected a radio, reread
the page, clicked Next, and tried Place order twice. SPA consistently
used six browser calls per attempt and had no standalone snapshots.
In the simpler frame fixture, two browser calls still yielded about
30k input per attempt against a 9.8k first request. The instrumentation
records the first request and cumulative usage per attempt, so it
cannot separately attribute the remaining input to tool definitions,
browser results, and other context.

In prompt round 1, calendar still took six snapshots across three
attempts. Checkout rose from four to seven and added about 47k input.
Most of the overall snapshot reduction came from easier tasks.

### Luna prompt round 2: Show how to select a radio and advance

One full suite, 14 fixtures × 3 at concurrency 9. Changed only the
typed tool's `fields` description to show a selected radio and the
visible Next control in one call. Compared against the saved control
with round 1's prompt reverted.

| Prompt | Passes | Input tokens | Output tokens | Estimated cost | Wall | Checkout calls |
|---|---:|---:|---:|---:|---:|---:|
| Saved control | 41/42 | 2,409,738 | 7,980 | $0.059 | 100 s | 28 |
| Round 2 | 42/42 | 2,402,988 | 8,015 | $0.068 | 100 s | 20 |

All three checkout attempts used the combined form. This example used
the same control numbers as the fixture, so the mechanism needs a
held-out check with different numbers. Baseline caching was higher.
Keep the description as the new control based on the checkout
improvement and the successful full suite; a single run does not
establish a suite-wide pass-rate improvement.

Round 2 repeat, unchanged worker, again 42 attempts: 39/42, 3,392,859
input, 9,241 output, $0.064 estimated, 167 s wall. Cached input rose
from 1,962,880 to 3,108,864, and uncached input fell from 440,108 to
283,995. One calendar worker clicked Next month 40 times and ended
with a reported failure on its own. That attempt used 1,075,805 input
and 106 s. Excluding the same calendar copy in both runs, the remaining
41 attempts used $0.0633 vs $0.0479, illustrating cache variation even
with the tool description held fixed. The other errors were choosing
standard shipping and buying Bamboo mug, both reported as successes.

Pre-example baseline repeat: 40/42, 2,558,357 input (2,320,512
cached), 8,677 output, $0.051 estimated, 93 s wall. The failed attempts
were one catalog and one calendar run. Checkout was 3/3. The radio
example was restored after the comparison. Both prompt settings had
higher cache reuse on their second run than on their first.

### Luna round 3: Open the requested fixture before the first model request

With `EVAL_BROWSER_HOST_OPEN=1`, the runner opens the fixture URL and
attaches the initial plain-text browser observation to the task. The tool
and role definitions remain fixed across this batch. Fixture-specific
data follows the shared instructions. All 42 opens were performed by the
host, and agents did not reopen their starting pages.

| Metric | Radio-example control | Host-open round |
|---|---:|---:|
| Passed | 42/42 | 41/42 |
| Input tokens | 2,402,988 | 2,032,008 |
| Cached input tokens | 1,962,880 | 1,618,432 |
| Uncached input tokens | 440,108 | 413,576 |
| Output tokens | 8,015 | 6,447 |
| Estimated cost | $0.068 | $0.061 |
| Wall | 100 s | 99 s |

The host-open round cut gross input by 15.4%. Cached share decreased
from 81.7% to 79.6%, and absolute uncached input decreased by 6.0%.
The single failure was buying Bamboo mug and reporting success. The
host closed all 42 tabs. Keep the change opt-in until a repeat checks
cache use and catalog reliability. The round missed the 2M goal by
32,008 input tokens.

### Luna round 4: Warm the host-open batch with one scored attempt

`EVAL_BROWSER_CACHE_WARMUP=1` runs the first scored attempt before
the normal parallel queue. A calendar worker again repeated Next month
and was interrupted. Compare the same remaining 41 attempts in both
runs. They scored 40/41 each.

| Metric | Host-open | Host-open with warm-up |
|---|---:|---:|
| Input | 1,885,811 | 1,905,523 |
| Cached share | 78.5% | 86.5% |
| Uncached input | 406,259 | 256,883 |
| Output | 6,124 | 6,185 |
| Estimated cost | $0.0585 | $0.0453 |

The interrupted attempt had already used 1,506,091 input (1,452,800
cached). Including its partial usage raises the batch to 3.41M input
and 90.9% cached. That figure reflects the navigation loop and is not
evidence that useful work reached the 90% target. The full batch took
about 230 s to interruption. The recovery verified zero owned tabs
remaining, but missed the original before/after user-seat checks.
The harness now rejects requests after App Server exit, verified with
a local process-exit stub.

### Luna round 5: Bounded scans in the typed browser tool

Enabled with `EVAL_BROWSER_BOUNDED_SCAN=1`. The new typed arguments
forward to the existing CLI scan with its four-click bound, preserving
the existing via-list scan. Smoke verified that the destination result
for January 2027 shows the disabled Monday and enabled Tuesday.
The full run held host-open, warm-up, model, and concurrency fixed.

| Metric | Host-open + warm-up | Bounded scan |
|---|---:|---:|
| Passes, including interruption as a failed attempt | 40/42 | 38/42 |
| Total input including interrupted attempts | 3,411,614 | 2,334,220 |
| Total output including interrupted attempts | 7,862 | 7,540 |
| Cached share including interrupted attempts | 90.9% | 75.1% |
| Estimated cost including interrupted attempts | $0.066 | $0.079 |
| Wall | about 230 s | 128 s |

Every calendar attempt reached January. One booked Tuesday as asked.
Two interpreted the fallback as seeking another Monday. They used
10 and 24 bounded scans with new month targets. The 24-scan attempt
was interrupted and its 411,109 input tokens are included above.
The App Server shutdown fix worked and the host closed all 42 tabs.
On the 40 matching attempts that exclude calendar copies 2 and 3,
input was 1,772,662 vs 1,756,538 and passes were 39/40 vs 38/40.
Keep the new tool option off by default. A cross-call repeat guard
or a precise fallback interpretation addresses different failure modes
from a single scan's click limit.

### Luna round 6: Check which Haiku gains carry over

The biggest Haiku gains came from the clean standalone worker, inlined
skill, host-open and host cleanup. Luna already starts isolated App
Server threads outside the repository with a short static role,
disabled apps and plugins, and host-managed cleanup. Host-open is
available and was enabled for this comparison. Claude Code's cache TTL
settings belong to the Haiku command and were not applied to Luna.

Haiku previously spent extra turns when the browser defaulted to brief
output. To test the same mechanism on Luna, one full suite used fuller
click and form replies. A fresh brief-output control ran the same day.
Both used 42 attempts at concurrency nine with warm-up and bounded scan
off. Explicit snapshots, scans, and initial host-open stayed brief.

| Metric | Brief control | Fuller click and form replies |
|---|---:|---:|
| Passes | 41/42 | 39/42 |
| Input tokens | 2,031,398 | 2,129,701 |
| Output tokens | 6,558 | 6,852 |
| Estimated cost | $0.061 | $0.086 |
| Wall time | 112 s | 103 s |
| Explicit snapshots | 28 | 20 |

Fuller output removed eight explicit snapshots but used four more
reported turns and led to two catalog misses and one unconfirmed
deletion. The existing brief mode adds row labels to table controls.
Dropping that mode also removed those labels from action snapshots,
so this round did not isolate reply size from item grounding.
The fuller replies were dropped. Ported the Haiku host-open cleanup
instead: Luna's initial observation now omits the browser tab ID,
profile and port line. This is a narrower change with no measured
full-suite token gain yet.
The metadata-free handoff smoke opened and cleaned up all three tabs.
Frame and dialog passed. Catalog still bought the wrong item (2/3).

### Shared page-only handoff, verified at 14 × 2

Haiku and Luna now use the same `misu-ai-browser open --page-only` option
for host-open. The browser emits the observation directly, so callers
can use it as text without parsing the metadata line. Ordinary open
still emits its metadata. The runner defaults to two repeats.

| Model | Passes | Input tokens | Output tokens | Cost reported by harness | Wall |
|---|---:|---:|---:|---:|---:|
| Haiku command | 28/28 | 440,624 | 14,759 | $0.018 | 68 s |
| Luna host-open | 27/28 | 1,287,371 | 4,202 | $0.039 | 70 s |

Both full runs cleaned up every tab. Luna bought Mug tree in one catalog
attempt and reported the failure. Luna's cost is an API-equivalent estimate.
Use these as 28-attempt verification runs. They do not isolate a token
savings effect from the code cleanup or compare directly to 42-attempt
totals.

### Luna: Port Haiku's checked catalog action sequence

Both Haiku catalog passes in the 14 × 2 run used the existing browser
pipeline with a destination click and Buy qualified by Enamel mug.
The experimental Luna `EVAL_BROWSER_CLICK_PATH=1` exposed two typed
label clicks through that same pipeline.

Both Luna catalog attempts tried the path, but supplied the entire
formatted table row as the qualifier. The browser stopped before Buy.
Both workers recovered and bought Enamel mug with a separate action.
This round verified that the shared pipeline rejects those targets.
It did not demonstrate that Luna can consistently use the shortcut
for the final click in a single call.

The two-click experiment was removed. Luna now defaults to host-open
and host cleanup. Use `EVAL_BROWSER_HOST_OPEN=0` for the original
model-initiated open path.
