# Handoff: web agents on Misu

The goal: a web task handed to `misu-web "TASK"` passes reliably, at the
fewest tokens, and leaves nothing behind (tabs, dialogs, the user's tabs
touched). One prompt serves every model: Haiku by default, `--model luna`
in Codex. Read `OPTIMIZATIONS.md` (what is in effect, and how to measure a
change) before changing anything below.

## The pieces

| File | What it is |
|---|---|
| `modules/wm/bin/misu-ai-browser` | The tool (Node, DevTools over the agent seat's Brave). Linked from the checkout, so edits are live. |
| `modules/wm/skills/misu-ai-browser/SKILL.md` | The compact skill, part of misu-web's system prompt (every word is read on every call). |
| `modules/wm/skills/misu-ai-browser/reference.md` | The rare cases, printed by `misu-ai-browser guide`. |
| `modules/wm/bin/misu-web` | The command: one clean `claude -p` or `codex exec` per task, the page opened first, its tabs closed after, the cost printed. |
| `modules/wm/skills/misu-web/prompt.md` | misu-web's role, the first half of its system prompt. |
| `modules/wm/skills/misu-web/SKILL.md` | What callers (Claude Code and Codex) see: how to hand a task over. |
| `test/browser-eval/` | `run.mjs` (runs, scores and compares), `tasks.mjs` (18 tasks), `server.mjs`, `fixtures/`, `browser-check.mjs` (the tool alone, no model). Usage in `.agents/skills/browser-eval/SKILL.md`. |

## Working with this user

- Commit only after they've seen the result and asked, every time; propose
  the message first. Messages follow the log's style: what changed, then the
  measurement in parentheses.
- Report results as tables, measured faithfully (same tasks, same day).
- Keep the prompt general: a fix for one site or one model goes in the tool
  (a clearer error, a new command), not the prompt.
- Prefer fewer files: merge into an existing one before adding another.
- GUI apps start only on seat 1 (`misu-ai-app open`), never from your shell.

## Gotchas

- The agents' Brave profile is shared, and fixture servers take free ports:
  `server.mjs` clears its origin's storage with the first page it serves,
  or a later run on the same port finds an earlier run's data.
- Scripts that run in the page are JavaScript template strings in the tool:
  a regex needs `\\s` there, or it matches the letter s.
- `pkill -f PATTERN` from a shell whose command line holds PATTERN kills that
  shell (exit 144). A fixture server started by hand needs its output folder
  to exist, or it dies at the first submission.
- In zsh, a task list in a variable is one word ("no such task"): write the
  names out, or use `${=T}`.
- Haiku sometimes adds `--as=misu-web`, a name nobody gave it; harmless.

## Next

1. Real sites. Every fixture passes in 3–7 turns; what's left shows up on
   real ones: sign-ins the user completes, Cloudflare, consent banners, slow
   SPAs, long pages, Drive-like pickers, receipts to print. Turn each failure
   into a fixture task (`tasks.mjs`) and, if the tool changes, a case in
   `browser-check.mjs`.
2. Luna's habits, fixed in the tool for both models: its `guide` call at the
   start of every task, and `--expect` on a final action whose text is
   already on the page (the action never runs).
3. Fewer turns, each to measure: site workflow memory (keep an agent's own
   commands for a site and print them on `open`; needs held-out sites), a
   GET search form printed as a URL template, thinking off against low
   effort.
4. Parallel agents: several misu-web calls at once each get their own tab
   set; a task that hands two agents `--as` names would test it.
