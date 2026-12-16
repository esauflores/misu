---
name: misu-ai-editor
description: 'Show code to the user in Zed: open, split, close, edit files. Your own Zed instance on Misu, which the user sees. To open, split or close files, run one command yourself, alone in its call (chains need the user''s approval): `misu-ai-editor PATH[:LINE]…`, `split LEFT[:LINE] RIGHT[:LINE]`, `-n DIR`, `close FILE…`, `quit`; `ok:` means done, and open files stay open, so open only new ones. For other Zed work (finding code and showing it, an edit, a layout) run `misu-ai-editor task "TASK"` from the project''s folder with a complete brief: a cheap task agent does it. Read this skill first for anything else.'
---

## A whole task: `misu-ai-editor task "TASK"`

The task agent is its own pi agent (`misu/work`, this skill and a short
prompt, nothing of your session) in your Zed instance. It starts with your folder
and what Zed shows. It prints its report, then one line of tool calls
and tokens. Exit status 1: it failed or said so.

- **The brief is all it knows**: give exact files, symbols, lines, the
  edit and the layout.
- **Edits**: it makes the edits the brief asks for. When an edit needs your
  context, make it with your own file tools, and give the task agent only
  the showing.
- **Trust**: a project the user never trusted opens in Restricted Mode.
  The task agent says so, and the user decides about trust.
- **The task agent first, then you**: it costs far less than you, so hand
  it the task first. When it fails (exit status 1, or a report that it is
  stuck), read its report and finish the task yourself with the commands
  under `# Code: your own Zed`, from where it stopped.
- `--timeout MIN` (default 6), `--model M` (default `work`; `plan` or `deep`
  for a harder task, `deep` only with the user's approval).

# Code: your own Zed

`misu-ai-editor` runs your own Zed instance on your seat, separate from the
user's, with the user's settings, theme, extensions and trusted projects.
Each command waits for Zed and prints what it shows: windows with their wm
id, panes, tabs (`*` marks the one showing) and cursors. It ends with a
receipt line. `ok: …` means done, with nothing left to check. Any other
line says what is missing.

```sh
misu-ai-editor src/main.rs:120              # a file, cursor on line 120, in its project's window
misu-ai-editor ~/Projects/app               # a project
misu-ai-editor src/a.rs src/b.rs            # two tabs of one pane, the last showing
misu-ai-editor split src/a.rs:10 src/b.rs   # side by side, a.rs left
misu-ai-editor -n ~/Projects/other          # another project in a new window; the others stay open
misu-ai-editor close README.md              # close that tab
misu-ai-editor restricted WINDOW            # an untrusted project: keep Restricted Mode
misu-ai-editor quit                         # quit it when done (it confirms)
misu-ai-editor state                        # what it shows, when you need it again
```

Paths can be relative. A file opens in the window of its open project. If
its project isn't open, the file opens with it (the folder with its `.git`
or project file). Give each command its own call: chains with `&&` or `;`
need the user's approval.

Make edits with your own file tools, then open the file at the changed
line: Zed reloads it from disk. Your Zed saves a file when the focus leaves
it (the user's autosave), so all text typed into a file tab goes into the
file. After a command, its window has your focus for keys
(`misu-ai-seat key …`). Do other GUI work in Zed (clicks, screenshots)
with `misu-ai-seat` (see its skill).

A project the user never trusted opens in Restricted Mode (no language
servers) behind Zed's trust prompt, and the command says so. The user
decides about trust: ask the user, or answer with
`misu-ai-editor restricted WINDOW`.

When the user switches your seat off (the robot in the bar), commands fail
with "seat 1 is paused". Stop, tell the user, and wait.
