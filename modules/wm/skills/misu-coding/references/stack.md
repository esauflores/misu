# Stack defaults

Use the existing project stack when it is already a good fit. Otherwise use
these defaults.

## Language defaults

- Python with uv for machine learning, data science, exploration, and MVPs.
- Kotlin with Gradle Kotlin DSL and Spring Boot for APIs and services that
  need strong robustness or a popular ecosystem.
- TypeScript with Bun and Next.js for frontend work.

Choose another language when the runtime, team, library, deployment, or
performance constraints require it. Record that reason in the recommendation.

Start new Python packages with the `uv init` defaults: the src layout
(`src/<package>/`) and the `uv_build` build backend. Do not add hatchling or
another backend unless a feature requires it. The user prefers these defaults,
and the src layout makes the tests import the installed package.

Use Groovy only when an existing Gradle project already uses Groovy build
files. Do not choose Groovy as the default language for new Kotlin services.
Use Ktor only when a small service needs fewer framework features.

Wait at least 7 days before using a newly released npm or bun package, and at
least 24 hours for a CLI tool from mise. Record an exception when a security
fix or an urgent compatibility fix needs less time.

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
