# Seats and agent tools

## Seats

A seat is an independent user of wm: its own pointer, keyboard focus,
workspace, scroll view, animations, clipboard, idle time and color. The
design is in `wm/README.md` and `wm/AGENTS.md` ("Design").

Misu's `modules/wm/config.json` sets `"seats": 6` and `"ai_workspace": true`:

- Seat 0 is the user.
- Seats 1 to 5 are agents'. Each stays on a workspace of its own, which the
  bar does not number.
- Seat 1's workspace is the AI workspace, workspace 0. The user opens it
  with Super+0 or its bar dot.

## Killswitch

One switch pauses every agent seat. While it is off, wm refuses every agent
seat's commands except `tree`, and `misu-ai-browser` checks it through
`wm msg seat 1 busy`.

Only the bar can flip it (`plugins/agent`). wm takes `pause` only from the
process of the layer surface that a pointer device clicked in the last 3
seconds, once for each click. A command or an agent's socket click does not
count.

## Which seat an app sees

- An app that the user launched sees only seat 0's `wl_seat`. An app that an
  agent seat launched sees that seat's and seat 0's. So the user can work in
  an agent's apps (QGIS, any Qt or GTK 4 app), but agents never in the
  user's.
- Apps that no seat launched (started by D-Bus or systemd, Nautilus
  included) count as seat 0's. The desktop portal sees every seat, so the
  agent answers the file dialogs that its own apps open. Its own workspace
  keeps it out of the user's.
- A one-seat app that an agent launched:
  - takes the user's seat if it keeps the first (Brave, Electron). Then the
    agent cannot drive it; `misu-ai-browser` uses DevTools instead.
  - takes the agent's seat if it keeps the last (Zed). Then wm carries the
    user's input to it through the agent's seat, so the user can still work
    in it.
- An agent's app that asks for full screen gets it in its own tile (Brave
  then hides its tabs and toolbar). It never covers a screen.
- There is no virtual-output workspace, uinput device or pointer overlay.

## Agent tools

The tools are in `modules/wm/ai/`, linked into `~/.local/bin`. Their skills
are in `modules/wm/skills/`, linked into `~/.agents/skills`, which pi
reads. The skill is the usage reference; this table is only the map.

| Tool | Drives | Notes |
|---|---|---|
| `misu-ai-seat` | seat `MISU_AI_SEAT` (default 1, never 0) | `open`, `list`, `focus`, pointer and keys, `view` (the focused window as text from the accessibility tree, with points to click), `shot`, `workspace`; anything else goes to `wm msg seat N` |
| `misu-ai-browser` | the seat's own Brave profile, over DevTools | trusted input events; screenshots off screen too |
| `misu-ai-editor` | a separate Zed for each agent seat (`~/.cache/misu-agent-zed-N`) | the user's settings, themes, extensions linked; trusted projects copied |
| `misu-ai-metrics [section…]` | nothing (read only) | JSON: frame pacing (`wm msg stats peek`), CPU, memory, temperature, battery, GPU, top processes, session errors |

`misu-ai-seat-view.py` makes the `view` text. `task-agent.mts` is the code
that the three `task` commands share (options, system prompt, tools,
the pi call, report); `misu-ai-seat-task.mts` and
`misu-ai-editor-task.mts` add what is their own.

## Task agents

`misu-ai-seat`, `misu-ai-browser` and `misu-ai-editor` each have a
`task "TASK"` command. It gives a whole task to a clean pi agent of its own:
`pi --mode json`, on the `misu/work` tier (DeepSeek, direct at the provider)
unless `--model` names another tier, and with `--effort` for its thinking
level. pi is the only agent tool: Claude Code and Codex are not the task
agents.

- Its system prompt ends with the skill's `task.md` and the skill from its
  first heading on (`--append-system-prompt`), and the task follows as the
  query.
- It starts from an empty folder (the editor's task: the caller's folder),
  with `-nc -ns -np -na` and `--no-session`: no AGENTS.md, skills, prompt
  templates or project config of the user's, and nothing saved. Its tools
  are only what its command needs: `bash`, plus `read` for the seat's
  screenshots and `read`, `edit` and `grep` for the editor.
- `cc-safety-net` loads, so a dangerous command or a read of a secret is
  blocked before the tool runs.
- The browser's task opens the task's page first and closes its tabs after.
  The editor's task gets what Zed shows before it starts. The seat's task
  gets the windows on its workspace and the focused window's view.
- `misu-ai-seat task` and `misu-ai-editor task` claim a free agent seat with
  a lock in `$XDG_RUNTIME_DIR/misu-ai-seat/`, so several tasks run at once.
- Each skill's description tells callers to use the task agent first.
- The report ends with the tier, the tool calls and the tokens, not a price:
  the provider plans and the Claude plan bill differently.

## Measuring the tools

The evals in `test/*-eval/` score the task agents on fixed tasks. See
[testing.md](testing.md).

## History

Misu tried design work in Canva and Figma, then removed it (2026-12-02). Its files
are in `~/.local/share/misu-archive/`.
