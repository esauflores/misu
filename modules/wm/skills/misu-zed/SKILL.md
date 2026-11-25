---
name: misu-zed
description: Hand a Zed task to misu-zed, a small clean agent in your own Zed on Misu. This line is its complete usage - `misu-zed "TASK"`, run from the project's folder, prints its report and what it cost, where TASK is a complete brief (the files or symbol, lines, layout, any edit to make, what to report). Use it to show code to the user in Zed, lay files out, or other work in Zed; run misu-ai-zed yourself when one command does it and you know the file and line.
---

# Zed tasks: misu-zed

`misu-zed "TASK"` runs one task in its own Claude (Haiku, a short prompt
with the misu-ai-zed skill, nothing of your session) and your Zed instance
on the agent seat, which the user sees. It starts knowing your folder and
what Zed shows, and prints its report, then one line of turns, tokens and
cost. Exit status 1: it failed or reported a failure.

- **The brief is all it knows.** Put in it everything the task needs from
  your conversation: exact files, symbols, lines, the edit, the layout.
- **Edits**: it makes the ones the brief asks for. Make your own with your
  file tools and hand it only the showing, when the edit needs your context.
- **Trust**: a project the user never trusted opens in Restricted Mode;
  it says so, and trusting is the user's call.
- `--timeout MIN` (default 6), `--model M` (default haiku; `luna` runs
  the same prompt in Codex).
