---
name: misu-coding
description: 'Coding choices: architecture, stack, Python, Modal, spikes. The user''s coding defaults on Misu: choose the simplest architecture for a new or existing system, rank competing fixes, refactors and performance work with RICE-E/L, pick the stack (languages, databases, APIs, auth, tests, deployment), write Python the user''s way (steps separated by blank lines, ruff, pyrefly), store data and run batch jobs on Modal, and run throwaway spikes before a real build.'
---

# Misu coding

The user's coding defaults, for every project on Misu. Favor the smallest
design that meets the real constraints, the existing project patterns, and a
small, reversible change with a clear test.

## Route the task

Read the reference that matches the task before you answer or write code:

| Task | Read |
|---|---|
| A new system, an architecture choice, a refactor plan, or competing fixes and performance options to rank | [references/architecture.md](references/architecture.md) |
| A language, framework, database, API, auth, test, deployment, cost or docs choice, or a new project | [references/stack.md](references/stack.md) |
| Writing, editing or reviewing Python, or a ruff or pyrefly warning in Zed | [references/python.md](references/python.md) |
| Data on a Modal Volume, or a batch job on Modal | [references/modal.md](references/modal.md) |
| An idea to try before the real build: "is this possible?", "compare A and B", a prototype | [references/spike.md](references/spike.md) |

- Use systematic-debugging for one bug with one clear cause.
- State one option and its reason when only one option can solve the problem.
- Use the existing project stack when it already fits; the defaults apply
  only to new choices.

## Always

- Inspect the problem and the current code before you recommend anything.
- Set a work limit (tokens, time, turns, attempts) before implementation, and
  stop at it. Ask before you raise it.
- Choose the design that solves today's problem; leave future problems to
  future evidence.
- In Python, separate the steps inside a function with one blank line, by
  judgment, and keep ruff and pyrefly clean (details in references/python.md).
