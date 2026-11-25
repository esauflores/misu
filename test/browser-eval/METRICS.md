# Measuring a browser change

The standard for every comparison of `misu-ai-browser`, its skill, misu-web
or the eval harness: what to run, what to report, and when a difference
counts. `FINDINGS.md` keeps the results; this file keeps the method.

## What to run

- **A control and a variant, measured the same day, on the same suite.** The
  suite is all 14 tasks × 2, named (with no names `run.mjs` runs only the 9
  non-smoke tasks; in zsh, a list in a variable needs `${=T}` to split):

  ```sh
  test/browser-eval/run.mjs --repeat 2 order login frame overlay spa dialog download editor feed search wizard paged signup calendar
  ```

  The control is the current tree, run fresh; history from another day
  doesn't stand in for it (network, cache state and the model service drift).
- **Nothing the runs use changes while they run**: the tool, the skill,
  misu-web, the hooks. Runs read them live from the checkout, so an edit
  mid-batch (even a broken one fixed a minute later) spoils that batch.
  Prepare the variant's edits, apply them between batches.
- **Two full runs per variant**, one after the other, never two batches at
  once (they share Brave and the agent seat). Identical runs differ by 5–8%
  in tokens in over 42 attempts (expect more over 28), so one run against
  one run shows nothing smaller than that.
- **One change per variant.** Changes measured together are reported
  together; don't attribute the result to one of them.
- **Real use only.** A variant counts only if the product does it too: a
  harness shortcut the user's agents wouldn't get (opening the page in the
  runner instead of a hook the caller runs, for one) measures the harness.
- **Say which harness.** By default the agents start in the checkout with
  your Claude Code setup: misu-web then also gets the checkout's git status
  and your claude.ai connectors' instructions, as in your real use.
  `EVAL_CLEAN=1` starts them in an empty folder outside git with no MCP
  servers: misu-web alone, the steadier reference for tool and skill
  changes. Compare only runs with the same harness.
- **Haiku** for misu-web (`--model haiku`); Luna has its own rounds and
  numbers (`LUNA-OPTIMIZATION.md`), never mixed into the same table.
- Turn a variant on with an `EVAL_*` variable or flag the runner records in
  `meta.json`, so history keeps it apart from the control.

## What to report

Print it with `compare.mjs`, control first:

```sh
test/browser-eval/compare.mjs control=RUN,RUN variant=RUN,RUN --tasks
```

RUN is a run's folder under `~/.cache/misu-browser-eval/` or the start of
its name (its time). Each figure is per full run, averaged over the
variant's runs; the variant's column also gives the change against the control.

| Metric | Why |
|---|---|
| Passed (of 42) | Scored from what the fixture site received, never from the agent's word |
| Tokens in, with cache reads and writes | The main cost driver: each turn re-reads the context. Reads cost 0.1×, writes 1.25× |
| Tokens out | Mostly thinking; about a third of the cost |
| Turns | The lever: a misu-web turn starts at about 5k fixed tokens |
| Commands (failed) | Failed commands are usually wasted turns |
| Cost index | Tokens weighed as the API prices them against input (cache writes 1.25×, reads 0.1×, output 5×), in thousands: **the number to judge on**, the same for every harness |
| Cost (reported) | A subagent's estimated share of the session's cost, or the `misu-web` command's own from Claude; compare it only within one harness |
| Wall | Noisy (network); reported, not judged on |
| Worst attempt's tokens in | A loop in one attempt hides in a total |
| Run-to-run spread | Tokens in, max − min over the mean: the noise of this sample |
| Tabs left, wrong RESULT lines | Must stay 0 |
| Other side effects | User tabs changed, system dialogs left, agent windows taking the user's seat, page changes by `eval`: must stay 0 |

`--tasks` adds each task's mean tokens in, turns and passes, to show where
a change acted.

## When a difference counts

- **Cost index and tokens:** the variant's change is larger than both variants'
  run-to-run spread, and it goes the same way in both of its runs.
- **The mechanism shows in the transcripts.** Check the tasks it should
  change (`commands.jsonl`, `subagent.jsonl` in each attempt's folder): the
  turns it meant to remove are gone, and no new ones took their place.
- **Pass rate:** a single failure in 42 is noise unless it is new in kind
  (a wrong item bought, a wrong RESULT line). A new kind of failure blocks a
  variant whatever it saves; read its transcript before anything else.
- Anything else is **flat**: drop it or rework it, and say so in
  `FINDINGS.md` (under "Tried and dropped", with the reason).

## Writing it down

Add the comparison to `FINDINGS.md`: the variant, the runs' times, the
`compare.mjs` table (passes, tokens in, turns, cost, worst attempt,
spread), what the transcripts showed, and whether it was kept.
