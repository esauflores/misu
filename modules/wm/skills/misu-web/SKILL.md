---
name: misu-web
description: Hand a web task to misu-web, a small clean agent in your own Brave on Misu. This line is its complete usage - `misu-web "TASK"` prints its report and what it cost, where TASK is a complete brief (the goal, the URL, the data to enter, what counts as done, what to report); several tasks at once, each in a background call. Use it for any web task (forms, orders, sign-ups, reading or comparing pages, downloads); browse with misu-ai-browser yourself when you need each page in your own context (a site you are building).
---

# Web tasks: misu-web

`misu-web "TASK"` runs one task in its own Claude (Haiku, a short prompt
with the misu-ai-browser skill, nothing of your session) and its own tabs
in your Brave, which the user can watch. Its page is open before it starts,
its tabs close when it ends, and it prints the report, then one line of
turns, tokens and cost. Exit status 1: it failed or reported a failure.

- **The brief is all it knows.** Put in it everything the task needs from
  your conversation: exact names, amounts, choices, and how to tell it is done.
- **A person's step** (a sign-in, a bot check, a captcha): it stops, keeps
  that tab open, and says which. Tell the user, and run a new task once
  they're through.
- **Files**: a screenshot or a download it didn't print comes back as a
  path. To upload one, give its full path in the brief; it can read files
  the brief names, and nothing else outside its empty folder.
- `--timeout MIN` (default 10), `--model M` (default haiku; `luna` runs it
  in Codex with the same prompt), `--no-open` (start on a blank tab).
