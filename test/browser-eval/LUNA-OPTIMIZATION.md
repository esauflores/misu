# Luna browser optimization

The subscription-backed eval runs through Codex App Server and
`misu-ai-browser`. Aim for under 2M input tokens across 42 attempts,
near 90% cached input, and a pass rate that holds up against the saved
control. Run one full suite per experiment at nine-way concurrency.
Report passes, input and output tokens, cached and uncached input,
estimated cost, and wall time. Cost is an API-equivalent estimate.

## What changed

Host-open moves initial navigation out of the model loop. The runner
opens the fixture and supplies its initial text and numbered controls.
Across 42 attempts, input fell from 2,402,988 to 2,032,008, and passes
went from 42/42 to 41/42.

Cache warm-up runs one scored attempt before the parallel batch. On 41
matched attempts, cached share rose from 78.5% to 86.5%, with 40/41
passes in each run. The remaining calendar attempt was interrupted.
It clicked Next month 54 times and used 1.51M input tokens. Including
it pushed the batch over 90% cached while raising total input to 3.41M.
Track the worst individual attempt alongside cache share.

Both experiments are saved in `21ebcc3`. Enable them with
`EVAL_BROWSER_HOST_OPEN=1` and `EVAL_BROWSER_CACHE_WARMUP=1`.
See [Findings](FINDINGS.md) for the full results.

## What the audit found

1. **Expose bounded navigation in Luna's typed tool.** The CLI
   already supports `scan --next=LABEL --until=text:TEXT --limit=4`.
   It checks the page before each click, uses a unique enabled
   navigation label, and stops at the target, a dialog, a repeated
   view, or the limit. Luna currently has only the scan mode with
   `find` and `via`.
2. **Add a backstop for repeated manual actions in a separate round.**
   A bounded scan cannot stop a worker that repeats individual clicks.
   Test a repetition or request budget independently. Include a stopped
   attempt in the pass-rate denominator and include its consumed usage.
3. **Record per-request usage before tuning the cache further.** The
   worker already puts stable instructions and tool definitions ahead
   of task-specific input. Record actual model request counts and cached
   input per request to distinguish cache behavior from fewer actions.
   The warm-up result is one sample.

## Proposed next round

> Expose the existing bounded scan through the typed Luna tool.
> Accept the observed navigation label as next and target page
> text as until, with a four-click limit. Preserve find and via
> scans. Tell Luna to use the bounded form when repeatedly advancing
> toward known text. Keep host-open, warm-up, and all other behavior
> fixed. Smoke-test that Next month stops at January 2027 and leaves
> the picker usable. Then run the full suite once. Compare navigation
> calls, maximum per-attempt input, calendar passes, suite input and
> output, cache use, estimated cost, and wall time. Record any
> manual-click loop that survives.

The subagent audit was read-only. The completed experiment is recorded
in [Findings](FINDINGS.md). Bounded scan remains opt-in. Two calendar
workers continued looking for Mondays after the requested Monday was
disabled. Both had already reached the right month. A request-level
limit did not prevent repeated scans with new destination text.

## Why the saved host-open run missed, and the 1.5M target

A local browser replay reproduced the catalog miss without purchasing.
The failed attempt scanned all pages, clicked Page 2, clicked Page 3,
then clicked control 17. On Page 2, control 17 was Buy for Enamel mug
($6.95). On Page 3 it was Buy for Bamboo mug ($7.05). The evidence
supports guarding the final action with the exact item label and
current view. It does not establish why the model advanced to Page 3.

The calendar trace is distinct. The failed workers reached the intended
month and identified the disabled Monday. They continued seeking another
Monday, even though the fallback was the first available date after
January 4. A per-call navigation bound cannot correct that interpretation
or prevent repeated calls. Test the fallback instruction and a cross-call
limit independently.

The 2,032,008-token host-open run used 188 reported turns (browser
tool calls and assistant messages), with 42 host opens, 75 clicks,
42 forms, and 22 snapshots. First requests totaled 425,333 input tokens.
Reaching 1.5M requires a 26% gross reduction. At the present context
size that is roughly 50 model requests, or an average of about 35.7k
input per attempt instead of 48.4k. Eliminating all standalone snapshots
would still leave a gap, and some snapshots provide required evidence.

A next tool experiment can execute a short, checked sequence of already
known actions in one call. For a final action following navigation,
resolve the exact item label again against the destination observation
and stop if the target is missing, disabled, or ambiguous. For lower
risk steps, combine already known form or navigation actions and return
the final observation. Measure fewer model requests and final-action
correctness on changed labels and layouts. Treat the 1.5M goal as
unverified until a full suite demonstrates it.
