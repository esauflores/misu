---
name: misu-ai-zed
description: Zed on Misu, in your own instance, which the user sees. For a Zed task (finding code and showing it, an edit to show, a layout, other work in Zed) run `misu-ai-zed task "TASK"` from the project's folder, where TASK is a complete brief (the files or symbol, lines, layout, any edit, what to report): a small clean agent does it and prints its report and cost. When one command does it and you know the file and line, run it yourself, each alone in its own call (no `cd`, `ls` or `echo $?` around it: chains need the user's approval) - `misu-ai-zed PATH[:LINE]…` (files open in their project's window as tabs, the last showing), `misu-ai-zed split LEFT[:LINE] RIGHT[:LINE]`, `misu-ai-zed -n DIR` (another window; open ones stay), `misu-ai-zed close FILE…`, `misu-ai-zed quit`. Each ends with an `ok:` receipt and exit 0 (done, nothing to check) or says what is missing and what to run; what is open stays open, so open only what is new. The skill itself covers typing and other GUI work in Zed.
---

## A whole task: `misu-ai-zed task "TASK"`

It runs in its own Claude (Haiku, this skill and a short prompt, nothing of
your session) and your Zed instance, starting with your folder and what Zed
shows, and prints its report, then one line of turns, tokens and cost.
Exit status 1: it failed or said so.

- **The brief is all it knows**: exact files, symbols, lines, the edit,
  the layout.
- **Edits**: it makes the ones the brief asks for. When an edit needs your
  context, make it with your own file tools and hand it only the showing.
- **Trust**: a project the user never trusted opens in Restricted Mode; it
  says so, and trusting is the user's call.
- `--timeout MIN` (default 6), `--model M` (default haiku; `luna` runs it in
  Codex).

# Code: your own Zed

`misu-ai-zed` runs your own Zed instance on your seat, separate from the
user's, with their settings, theme, extensions and trusted projects. Each
command waits for Zed, prints what it shows (windows with their wm id,
panes, tabs, `*` the one showing, cursors) and ends with a receipt line:
`ok: …` means done, nothing left to check; anything else says what is
missing.

```sh
misu-ai-zed src/main.rs:120              # a file, cursor on line 120, in its project's window
misu-ai-zed ~/Projects/app               # a project
misu-ai-zed src/a.rs src/b.rs            # two tabs of one pane, the last showing
misu-ai-zed split src/a.rs:10 src/b.rs   # side by side, a.rs left
misu-ai-zed -n ~/Projects/other          # another project in a new window; the others stay open
misu-ai-zed close README.md              # close that tab
misu-ai-zed restricted WINDOW            # an untrusted project: keep Restricted Mode
misu-ai-zed quit                         # quit it when done (it confirms)
misu-ai-zed state                        # what it shows, when you need it again
```

Paths may be relative. A file opens in the window of its open project, or
else with its project (the folder with its `.git` or project file). Give
each command its own call: chains with `&&` or `;` need the user's approval.

Make edits with your own file tools, then open the file at the changed
line: Zed reloads it from disk. Your Zed saves a file as soon as focus
leaves it (the user's autosave), so whatever is typed into a file tab
lands in the file. A command's window has your focus right after it, for
keys (`misu-ai-seat key …`); other GUI work in Zed (clicks, screenshots)
goes through `misu-ai-seat` (its skill).

A project the user never trusted opens in Restricted Mode (no language
servers) behind Zed's trust prompt, and the command says so. Trusting is the
user's call: ask them, or answer with `misu-ai-zed restricted WINDOW`.

When the user switches your seat off (the robot in the bar), commands fail
with "seat 1 is paused": stop, tell the user, and wait.
