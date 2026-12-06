# Spikes

A spike is a throwaway experiment that answers a feasibility question before
the real build. Use one when the answer needs running code. When docs or the
code already answer the question, research it instead. When the idea is
already validated, build the real thing.

## 1. Decompose

Break the idea into 2 to 5 independent questions, one spike each. Write each
question as Given/When/Then with an observable result:

| # | Spike | Validates (Given/When/Then) | Risk |
|---|---|---|---|
| 001 | stream-tokens | Given a WebSocket connection, when the model streams tokens, then the client gets each chunk in < 100 ms | High |
| 002a | parse-pdf-pdfjs | Given a multi-page PDF, when pdfjs parses it, then the text keeps its structure | Medium |
| 002b | parse-pdf-camelot | Given the same PDF, when camelot parses it, then the text keeps its structure | Medium |

- A comparison spike asks the same question with different approaches: one
  number, letter suffixes.
- Order by risk: the spike most likely to kill the idea runs first.
- When the idea depends on external data, the data itself is usually the
  riskiest question (is it cut, labeled, reachable, allowed). Check one
  sample by eye before any bulk download, upload or paid compute.

Show the table and let the user drop, reorder or reframe spikes before any
code. Skip this step only when the user names one exact spike.

## 2. Research, then build

For each spike, compare the credible approaches in a short table (tool, pros,
cons, maintained or not) and pick one with a reason. Skip the research for
pure logic.

Build one standalone folder per spike: `spikes/NNN-name/` with a `README.md`
and the code. Hardcode values; skip bundlers, Docker and config systems
unless the question needs them. Prefer output the user can try: a CLI that
prints results, then a small HTML page, then one endpoint, then a test.

Test edge cases and follow surprises; one happy-path run is not a verdict.
Run comparison spikes back to back, or in parallel agents when each needs
real engineering.

## 3. Verdict

Each spike's `README.md` ends with:

```markdown
## Verdict: VALIDATED | PARTIAL | INVALIDATED

### What worked
### What didn't
### Surprises
### Recommendation for the real build
```

PARTIAL lists its constraints. INVALIDATED with a clear reason is a
successful spike. For a comparison, add a head-to-head table (quality, setup,
speed, edge cases) and name the winner for this use case.

When the user asks what to spike next, look for integration risks between
validated spikes, unproven data handoffs, assumed capabilities, and other
angles on PARTIAL or INVALIDATED spikes. Propose 2 to 4 as Given/When/Then.

Keep spike code throwaway: the real build starts clean.

Adapted from the GSD project's `/gsd-spike` workflow, MIT © 2025 Lex
Christopherson (github.com/gsd-build/get-shit-done).
