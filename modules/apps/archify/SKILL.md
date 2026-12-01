---
name: archify
description: "Create validated architecture, workflow, sequence, data-flow, lifecycle/state, ERD, class, tree, timeline and waterfall diagrams as standalone HTML. Accept requirements or Mermaid; inspect repository evidence for code-backed diagrams. Use when visualizing systems, API calls, pipelines, schemas, histories, timings, or everyday steps, parts, relationships and states. Also a one-page explainer, only when the user asks for an answer as a page. Not for dashboards."
license: Apache-2.0
metadata:
  version: "3.2-misu"
  author: tt-a1i (shortened for Misu)
---

# Archify

Misu's copy, shortened: Misu installs it over upstream's SKILL.md
(`modules/apps/archify/`), and its skin gives every page one look: dark and
still, the diagram in a panel that fills the window, the legend and zoom in
its bottom corners, a node's card beside it on a click, and no style, theme
or motion controls. Leave the layout to the skin: don't size the viewBox or
place the legend for it. The references, schemas, examples and CLI are
upstream's.

Make a page that is the diagram and little else: the diagram, its title and a
legend. Keep it simple.

## Where files go

Run commands from your working directory. Unless the user names a place, give
each request its own folder `.archify/<type>-<slug>-<YYYYMMDD-HHMMSS>/` there
(local time), holding `candidate.json` and `<slug>.html`; reuse it for repairs.
Set `meta.output` to the HTML's path relative to the working directory. In
commands, `bin/archify.mjs` stands for its path in this skill's folder.

## Choose the type

| Type | Use for | Schema | Example |
|---|---|---|---|
| `architecture` | Components, services, boundaries, infrastructure; what something is made of | `schemas/architecture.schema.json` | `examples/web-app.architecture.json`; deployment repos: `examples/production-deployment.architecture.json` |
| `workflow` | Processes, approval gates, tool calls, runbooks, CI/CD, step-by-step plans | `schemas/workflow.schema.json` | `examples/agent-tool-call.workflow.json` |
| `sequence` | API call chains, request lifecycles, async traces, back-and-forth | `schemas/sequence.schema.json` | `examples/cache-miss-request.sequence.json` |
| `dataflow` | Pipelines, ETL/ELT, lineage, where money or documents go | `schemas/dataflow.schema.json` | `examples/product-analytics.dataflow.json` |
| `lifecycle` | States and transitions, retries, waiting and terminal states | `schemas/lifecycle.schema.json` | `examples/deployment-release.lifecycle.json` |
| `erd` | Tables, columns, keys, cardinality | `schemas/erd.schema.json` | `examples/orders.erd.json` |
| `tree` | Single-parent containment: module trees, feature breakdowns, org charts | `schemas/tree.schema.json` | `examples/payment-platform.tree.json` |
| `class` | Classes, interfaces, selected members, and the relations between types | `schemas/class.schema.json` | `examples/payments.class.json` |
| `timeline` | When things happened, on a proportional clock with source lanes | `schemas/timeline.schema.json` | `examples/payment-incident.timeline.json` |
| `waterfall` | Where the time went: span durations, overlap and nesting | `schemas/waterfall.schema.json` | `examples/checkout-request.waterfall.json` |

If the choice is unclear, `node bin/archify.mjs guide "<scenario>" --json`.

## Write the candidate

1. Read [Authoring defaults](references/authoring-defaults.md), the type's
   example and, for every type but `architecture`, its schema and
   `schemas/common.schema.json`. Examples show shape, not facts: fresh IDs,
   wording and layout. For a real codebase, read
   [Repository authoring](references/repository-authoring.md) and trace the
   behavior in the source first.
2. Keep it simple:
   - Only the nodes the question needs, about 4 to 9; more is two diagrams.
     Merge nodes that always travel together; drop an edge the layout
     already says.
   - Short labels: a name, and a sublabel only for a port, protocol or role.
     Relationship labels of a word or two.
   - No `cards`, `meta.subtitle`, `meta.visual_preset` or `meta.animation`;
     omit `meta.legend` (the automatic one is right). Anything worth saying
     beyond the diagram goes in your reply, in a sentence.
   - Automatic routes; add routing only when a check asks for it.
   - `meta.quality_profile`: `"showcase"`.
3. ERD: every physical column goes in `entities[].attributes` with its SQL
   type; `key` takes a role or a list (`["pk", "fk"]`), and every `fk` needs
   `references` like `"orders.id"`. Give tables of one domain the same `tag`
   and place them in one solid rectangle of `row`/`col` cells, one domain
   per column. Over about 8 tables or 50 fields, use `"standard"` quality.
4. Write the complete candidate, then run:

   ```bash
   node bin/archify.mjs finalize <type> <candidate.json> <output.html> --quality showcase --json
   ```

   Add `--repo-root <repo-root>` for a repository-backed diagram. A
   non-zero exit is never success: read the failing gate in its output, fix
   that part of the candidate (see
   [the repair rules](references/delivery-contract.md#failed-finalize-and-candidate-repair)
   and, for tangled architecture routes,
   [Architecture layout repair](references/architecture-layout-repair.md)),
   and run the same command again with `--out-dir <folder>/review-<n>`.
   Ignore the receipt's update notice and review recommendations.

## Mermaid input

Read Mermaid for its meaning and write fresh Archify JSON:
`flowchart`/`graph` → `workflow` (or `architecture` for a component map),
`sequenceDiagram` → `sequence`, `stateDiagram` → `lifecycle`,
`erDiagram` → `erd`, `classDiagram` → `class`.

## Explainer pages

Only when the user asks for an answer as a page ("make it a page", "an
explainer"): read [Explainer authoring](references/explainer-authoring.md),
write the draft, and run `node bin/archify.mjs finalize explainer <draft>
<output.html> --json`. Never make one unasked, and don't offer modes.

## Language

Write labels, explainer text and the reply in ASD-STE100 Simplified
Technical English, at about 80%: short sentences, the active voice, simple
tenses, common words, one word for one meaning, instructions in the
imperative. Break a rule when it makes the text less clear. Names, code,
commands and paths stay as they are.

## Show it

When the user asks to see the page, open it once as a tab in their running
Brave: `wm msg spawn brave-origin file://<absolute path>` (never
`--new-window`). After a repair or a re-render of the same file, don't open it
again: each spawn adds a new tab. The tab already shows that file, so tell the
user to reload it (F5). Open it again only for a new file or when the user
asks.

## Reply

One line: a Markdown link to the HTML, titled by its subject, with its
absolute path, plus anything that changes how to read it (values
illustrative, parts left out). Add a sentence of takeaway only when the user
asked to understand a system. Don't recap commands, repairs or checks; if
asked, "Automated checks passed; not visually reviewed." If the page is
already open in the user's Brave (you opened it earlier in this conversation),
end the reply with a reminder: "Reload the open tab (F5) to see the change."
