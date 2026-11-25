# Luna Zed optimization

`test/zed-eval/run.mjs --model luna` runs the nine Zed tasks through a
subscription-backed Codex App Server worker at low reasoning effort. Each
attempt gets a fresh ephemeral thread, fixture copy, and Zed instance. The
worker can call the existing `misu-ai-zed` operations and search, read, or
edit fixture files through typed tools. The existing scorer checks Zed's
saved state and the resulting files.

The experiment ports the browser worker's initial state handoff to Zed.
The control asks Luna to call `state` itself. The variant collects the same
state before the turn and includes it with the task. Runs are serial because
Zed actions share the agent seat's focus.

## Reproduce

Run these on a Misu session with a signed-in Codex CLI. Each batch runs all
nine tasks twice. Alternate modes and run two batches per mode, following
the [metrics guide](../browser-eval/OPTIMIZATIONS.md#measuring-a-change).

```sh
for mode in 0 1 0 1; do
  EVAL_ZED_HOST_STATE=$mode test/zed-eval/run.mjs --model luna --repeat 2
done
test/zed-eval/compare.mjs control=RUN,RUN host-state=RUN,RUN --tasks
```

`meta.json` records the mode. Each attempt's `transcript.jsonl` records tool
calls, their results, and model request usage. Dollar figures are
API-equivalent estimates at the same rates as the Luna browser benchmark.

## Host results, 2026-11-25

Control batches started at `09-39-02` and `09-47-38` UTC. Handoff batches
started at `09-43-41` and `09-51-42` UTC. The table gives averages per
18-attempt batch, except for the pass totals.

| Metric | Control | Host state |
|---|---:|---:|
| Passed across both batches | 34/36 | 34/36 |
| Input tokens | 729k | 571k (−21.7%) |
| Cached input | 518k (71%) | 405k (71%) |
| Uncached input | 211k | 166k |
| Cache writes | 0 | 0 |
| Output tokens | ~3k | ~3k (−5.5%) |
| Model requests | 71.5 | 55.5 (−22.4%) |
| Tool calls | 53.5 | 39.5 |
| Failed tool calls | 2.5 | 5.5 |
| Estimated cost | $0.028 | $0.022 |
| Cost index | 278.6k | 221.4k |
| Wall time | 259 s | 227 s |
| Worst attempt, input tokens | 84k | 85k |
| Cost-index spread | 55% | 46% |
| Wrong RESULT lines or Zed windows left | 0 | 0 |

Host state is the default for the Luna eval. Input fell in both pairs
(20% and 24%), more than either mode's input spread (4% and 9%).
The transcripts show why: model-issued state calls fell from 36 to two
across the two batches. Estimated cost also fell in both pairs, but its
20.5% average reduction was smaller than the within-mode spread.

Both modes passed every task except quit, which passed two of four
attempts in each mode. In the failed attempts Luna selected the action
for closing tabs instead of quitting Zed. The handoff also had more
rejected tool calls, including split and new-window calls with the
wrong number of paths. The 85k worst handoff attempt was a review that
still passed.
