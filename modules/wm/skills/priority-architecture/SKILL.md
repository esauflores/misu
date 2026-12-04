---
name: priority-architecture
description: Choose and design the simplest software architecture for a new or existing system, compare layered architecture, modular monoliths, and microservices, and rank options and work with RICE-E/L. Use for new projects, stack choices, system design, refactors, performance work, and competing fixes.
---

# Priority Architecture

## Purpose

Use this skill when a project needs an architecture choice, a refactor plan,
or a ranked list of fixes. It favors the smallest architecture that meets the
real constraints.

## Route the task

- Use system design and the relevant defaults for a new system or stack.
- Use RICE-E/L for competing fixes, refactors, and performance options.
- Use systematic-debugging for one bug with one clear cause.
- State one option and its reason when only one option can solve the problem.

Inspect the problem first. Keep the ranking current. Choose the simplest
architecture that meets the constraints.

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

## Language defaults

Use the existing project stack when it is already a good fit. Otherwise use
these defaults:

- Python with uv for machine learning, data science, exploration, and MVPs.
- Kotlin with Gradle Kotlin DSL and Spring Boot for APIs and services that
  need strong robustness or a popular ecosystem.
- TypeScript with Bun and Next.js for frontend work.

Choose another language when the runtime, team, library, deployment, or
performance constraints require it. Record that reason in the recommendation.

Use Groovy only when an existing Gradle project already uses Groovy build
files. Do not choose Groovy as the default language for new Kotlin services.
Use Ktor only when a small service needs fewer framework features.

Wait at least 24 hours before using a newly released dependency. Record an
exception when a security fix or an urgent compatibility fix needs less time.

## Visual web defaults

Treat visual capability as a normal web requirement. Install these tools by
default for web projects:

- Tailwind CSS for styling and responsive layout.
- Three.js for 3D scenes and WebGL.
- Motion for React UI, layout, gesture, and scroll animation.
- Anime.js for lightweight DOM, SVG, and object animation.
- GSAP for complex timelines, scroll choreography, and precise sequencing.
- React Flow for node-based editors and workflow canvases.
- ELK.js for automatic layout of dynamic workflow graphs.

Install the full visual stack by default. Use each library only when its role
fits the feature. Do not create duplicate animation systems without a reason.

## API defaults

Use REST, JSON, and OpenAPI for normal API contracts.

Keep both live transport options available:

- Use SSE for server-to-browser streams, progress, notifications, and AI output.
- Use WebSocket for two-way sessions, chat, collaboration, and live control.

Use SSE when the browser mainly receives events. Use WebSocket when both sides
send frequent events.

## Authentication defaults

Use Auth0 with OIDC and OAuth2 for authentication.

- Next.js: use Auth0's browser and session integration.
- Spring Boot: use Spring Security as the resource server.
- Python: validate Auth0 JWTs with OIDC metadata and JWKS.

Keep authorization checks in the backend. Store Auth0 secrets in environment
variables. Use the standard protocols so the same identity system works across
the language stack.

## Testing defaults

Treat testing as a required part of the architecture. Measure user-visible
functionality, business rules, and failure behavior. Test behavior instead of
implementation details or code style.

Use three test tiers:

- Unit tests: verify isolated business rules, calculations, validation, and
  edge cases.
- Integration tests: verify database, API, authentication, queues, and other
  component boundaries with real contracts.
- End-to-end tests: verify the critical user journeys and acceptance criteria
  through the running system.

Use the smallest tier that proves the behavior. Add higher tiers when the
behavior crosses a component or represents a critical user journey.

Test the acceptance criterion before or with the change. Add a regression test
that fails before a bug fix. Record a baseline and repeat the same measurement
for performance work.

Use these tools by language:

- Python: pytest.
- Kotlin: JUnit.
- TypeScript: Bun test.
- Browser behavior: Playwright.

Test the success condition, the main failure path, and the business invariants.
Use coverage as a signal, not as the goal. Add broader tests when the change
reaches more components or carries greater business risk.

## Tool and deployment defaults

- Use mise as the tool manager.
- Use Docker Compose for local services.
- Use Railway as the current deployment platform.
- Define Railway projects with TypeScript Infrastructure as Code in `.railway/railway.ts`.
- Review changes with `railway config plan` before applying them.
- Apply reviewed Railway plans from GitHub Actions after a pull request merges.
- Read the [Railway Infrastructure as Code guide](https://docs.railway.com/infrastructure-as-code) for the current commands and workflow.
- Use Railway IaC for services, resources, environments, regions, and replica counts.
- Check the [Railway IaC reference](https://docs.railway.com/infrastructure-as-code/reference) before assuming a setting is declarative.
- Use the [Railway Public API](https://docs.railway.com/integrations/api/manage-services) for documented service settings that IaC does not expose.
- Use the Railway CLI for documented workspace usage limits.
- Use Ansible for repeatable host provisioning when a self-managed host is needed.
- Use Terraform only for multi-provider infrastructure or external resources that Railway IaC cannot manage.

Keep Ansible idempotent. Let Ansible configure the host and run Docker Compose.
Use Kubernetes only when the scale or orchestration needs justify it.

## Background job defaults

- Use [Railway Cron Jobs](https://docs.railway.com/cron-jobs) for scheduled,
  short-lived tasks.
- Use a separate Railway worker service for long-running background work.
- Start with a database-backed job table for small workloads.
- Add Redis Streams, RabbitMQ, or a language queue only when concurrency,
  throughput, or cross-language work requires it.

Make every job idempotent. Add a timeout, bounded retries with backoff, a
failure state, and a way to inspect or replay a failed job.

## Quality and operations defaults

- Use GitHub Actions as the first CI choice.
- Use environment variables for secrets.
- Keep secrets out of source files, images, and logs.
- Use Prometheus for metrics.
- Check accessibility, SEO, responsive layout, and frontend performance.

## Cost and capacity defaults

Measure real CPU, memory, storage, and network use before changing limits.
Use Railway's [pricing](https://docs.railway.com/pricing), [cost control
guide](https://docs.railway.com/pricing/cost-control), and service metrics.

- Treat plan limits as ceilings, not targets.
- Set a usage alert for the expected monthly spend.
- Set a hard usage limit only when the team accepts a full workload shutdown at that limit.
- Ask the user before changing a billing alert, hard limit, Serverless setting,
  replica limit, or applying an IaC plan.
- For cheap programming work, use a `$5` workspace alert and the lowest
  Railway hard limit that the current plan allows.
- Railway currently documents `$10` as the minimum hard limit. Recheck the
  current plan before applying a billing limit.
- Start with safe replica CPU and memory limits from observed peak use.
- Increase replica limits when metrics show that the service needs more capacity.
- Leave enough memory headroom to prevent crashes during normal spikes.
- Use private networking for service and database traffic inside Railway.
- Enable Serverless by default for low-traffic or non-latency-sensitive projects.
- Keep Serverless off when cold starts or sleep can break the service contract.
- Recheck cost and capacity after a major dependency, traffic, or feature change.

Keep CPU and memory replica limits, Serverless settings, and workspace billing
limits outside IaC unless the current IaC reference exposes them. The Public
API supports `sleepApplication` for Serverless, and the CLI supports workspace
usage limits. As checked on 2026-12-04, the public API documents reading, but
not writing, CPU and memory replica limits.

Scale vertically while one service owns the workload. Scale horizontally when
the service is stateless and replicas improve capacity or availability.

## Documentation defaults

Keep the repository as the single source of truth.

- Use Markdown in the repository.
- Use `README.md` for setup and quick use.
- Use `docs/` for guides and operations.
- Use `docs/adr/` for architecture decisions.
- Use OpenAPI as the API contract and generate its reference pages.
- Use MkDocs Material to publish the documentation.
- Use Mermaid for small diagrams and Archify for larger architecture diagrams.

Publish the documentation with GitHub Actions and GitHub Pages. Do not create
a separate wiki when the repository can hold the source and the published site.

## Database defaults

Use the existing database when it is already a good fit. Otherwise use these
defaults:

- SQLite for data exploration and MVPs.
- DuckDB for data science and analytical work.
- PostgreSQL for services that need strong robustness, concurrency, or
  operational guarantees.

Do not choose PostgreSQL as the first option only because it is a production
database. Choose it when its extra operational cost solves a real constraint.

Choose database tooling by the service language:

- TypeScript: use Drizzle ORM and `drizzle-kit` for the schema and migrations.
- Python: use SQLAlchemy as the general database interface.
- Python with DuckDB: use SQLAlchemy with `duckdb-engine`, or the native
  `duckdb` package when analytical features need direct access.

Use TypeScript alone when it meets the project needs. Add Python when the
project needs data science, machine learning, exploration, or a separate data
service. Keep one migration owner for each database.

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
