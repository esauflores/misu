# Architecture and ranking

## System design

Use a modular monolith as the default architecture for one product with several
business areas. Keep clear internal modules, data ownership, API boundaries,
and tests.

Use a layered architecture for a small system with simple business rules and
few boundaries. Use the basic flow `API -> application -> data access`.

Add a separate worker when background work needs its own lifecycle or scaling.
Use microservices only when independent deployment or scaling is required, or
when ownership, security, or failure isolation justifies the extra boundary.

Choose the architecture with these examples:

| Architecture | Use case | Example |
|---|---|---|
| Layered | Small system with simple business rules | A CRUD admin panel |
| Modular monolith | Several business areas with one deployment | A SaaS app with billing, orders, and notifications |
| Microservices | Independent deployment or scaling | An e-commerce system with separate checkout, search, and media services |

Before implementation, describe the system at the smallest useful level:

- Components and the responsibility of each component.
- Data ownership and the direction of data flow.
- Synchronous and asynchronous calls.
- Authentication and authorization boundaries.
- Failure paths, retries, and recovery.
- The tests and observability for each important boundary.

Use a short note for small systems. Use diagrams when components or failure
paths interact.

## Order of decisions

Use this order:

1. State the problem, users, business outcome, budget, deadline, expected load,
   compliance needs, and one measurable acceptance criterion.
2. Inspect the current code, data flow, tests, and runtime evidence.
3. List the smallest architecture that can solve the problem.
4. List alternatives only when they solve a real constraint.
5. Rank the options with RICE-E/L.
6. Recommend one option after the inspection.
7. Set a work limit before implementation.
8. Stop when the limit is reached, the success condition is met, or new evidence changes the ranking.

Prefer an option with:

- Fewer moving parts.
- Existing project patterns.
- A small and reversible change.
- A clear test.
- No speculative abstraction.

Do not recommend a complex design because it may help a future problem.

## RICE-E/L

Use this variation:

score = (R × I × C) / E

- R is Technical Reach: how much of the architecture or performance path the change covers.
- I is Impact on the business outcome: use 0.25 for minimal, 0.5 for low, 1
  for medium, 2 for high, and 3 when the change blocks or unblocks the outcome.
- C is Confidence: a value from 0 to 1.
- E is AI Execution cost: expected model tokens, tool calls, wall time, and
  change risk. Use one of 1, 2, 3, 5, 8, or 13.
- L is the hard Limit. It does not enter the score.

Record monthly running cost and maintenance cost in Evidence. Use these costs
to decide between options when scores are within 20%.

For architecture work, score R as follows:

- 0.25: one isolated function or leaf component.
- 0.5: one component.
- 1: one subsystem.
- 2: several connected subsystems.
- 3: a core or cross-cutting architecture path.

For performance work, score R by bottleneck coverage:

- 0.25: a rare code path.
- 0.5: a small workload share.
- 1: a noticeable workload share.
- 2: the main hot path.
- 3: a system-wide performance path.

Use E = 1 for a small, local, well-understood change. Use E = 13 for a large, uncertain change with many files, tests, or external actions.

Example:

| Option | R | I | C | E | Score |
|---|---:|---:|---:|---:|---:|
| Reuse the existing API path | 2 | 2 | 0.9 | 3 | 1.2 |
| Add a new service | 3 | 3 | 0.6 | 13 | 0.42 |

Choose the existing API path because it has the higher score and lower
execution cost. Set a limit before implementation, such as 20k tokens and
30 minutes.

Record L before work starts:

L = 20k model tokens, 30 minutes, 8 turns, and 3 implementation attempts

Stop when the first limit in L is reached. Report the remaining risk and the next
smallest useful action. Ask before increasing L.

## Live ranking

Keep this table current after each important discovery:

| Option | Problem solved | R | I | C | E | Score | Evidence |
|---|---|---:|---:|---:|---:|---:|---|
| Simple option | ... | ... | ... | ... | ... | ... | ... |

Use the same scale for every option. Do not hide an option because it has a
low score. Explain why the recommendation wins.

When scores are within 20%, choose the option with the lower E. If E is equal,
choose the option with fewer components and easier rollback.

## Final recommendation

End with:

1. The selected option.
2. The evidence that supports it.
3. The work limit L.
4. The first implementation step.
5. The verification command or observable success condition.
6. The risks that remain outside the limit.

## Limitations

This skill does not replace domain review, security review, legal review, or
load testing. Re-score the options when new evidence changes the constraints.
Do not treat the default stack as a requirement when the project has a better
existing fit.

## Troubleshooting

| Problem | Cause | Solution |
|---|---|---|
| The ranking keeps changing | The constraints or evidence are unclear | Write the success condition and inspect the current system again |
| A complex option keeps winning | The execution cost is too low | Increase E for unknown files, tools, tests, and rollback risk |
| The score hides a serious risk | The risk is not in Impact or Confidence | Record it in Evidence and report it as remaining risk |
| The limit is reached first | The task is larger than the current scope | Stop, report the risk, and ask before increasing L |
