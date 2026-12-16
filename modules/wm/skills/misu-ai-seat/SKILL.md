---
name: misu-ai-seat
description: 'GUI app tasks: forms, settings, dialogs, reading a window. Your own wm seat on Misu (seat 1), which the user can watch. For a task in a GUI app run `misu-ai-seat task "TASK"` with a complete brief (app or window, values, what counts as done, what to report): a cheap task agent does it and prints its report. Read this skill first to drive the seat yourself: for a screen you need in your own context, or after its task agent fails. The web: misu-ai-browser; code in Zed: misu-ai-editor.'
---

## A whole task: `misu-ai-seat task "TASK"`

The task agent is its own pi agent (`misu/work`, this skill and a short
prompt, nothing of your session) on your seat. It starts with the windows on your
AI workspace. It prints its report, then one line of tool calls and
tokens. Exit status 1: it failed or said so.

- **The brief is all it knows**: give the app or window, exact values, and
  how to tell it is done. To start an app, name its command.
- **The task agent first, then you**: it costs far less than you, so hand
  it the task first. When it fails (exit status 1, or a report that it is
  stuck), read its report and finish the task yourself with the commands
  under `# Your own seat`, from where it stopped.
- `--timeout MIN` (default 6), `--model M` (default `work`; `plan` or `deep`
  for a harder task, `deep` only with the user's approval).

# Your own seat

Everything goes through `misu-ai-seat`, on seat 1 and its AI workspace
(the user opens it with Super+0 or its dot in the bar), or on the seat that
`MISU_AI_SEAT` names. Each `task` takes a free agent seat of its own, so
several tasks can run at once, each in a background call:

```sh
misu-ai-seat open foot             # start an app: an executable command, not a desktop entry
misu-ai-seat list                  # the windows on your workspace, with their IDs
misu-ai-seat focus WINDOW_ID
misu-ai-seat view [WINDOW_ID]      # the focused window as text: controls, their state, the point to click
misu-ai-seat shot                  # a screenshot of your view; prints its path
misu-ai-seat click Submit          # a control by its label (as view shows it), found when it runs
misu-ai-seat click 300 200         # or a point; also double-click, move X Y, drag X1 Y1 X2 Y2
misu-ai-seat fill Email 'ada@example.com'   # a field's text; a check box: true/false;
misu-ai-seat fill Plan Team                  # a drop-down: its choice; a slider: a number
misu-ai-seat scroll 0 3 658 400    # 3 wheel steps (~70 px each) down at 658,400; negative is up
misu-ai-seat type 'hello world'
misu-ai-seat key ctrl+shift+t
misu-ai-seat key Right 50          # a key pressed 50 times (a slider's steps)
misu-ai-seat workspace             # back to your own workspace
misu-ai-seat animations off        # anything else goes to wm msg seat N
```

`click`, `fill`, `type`, `key` and `scroll` print what changed in the
window: `now:` lines (new or changed) and `gone:` lines. Other replies are
JSON: check `error` and the exit status. `open` confirms the launch, not a
window: run `list` after it.

Look with `view` before you act. Each control's line ends with the point to
click (`at X Y`). The text the window shows follows in reading order.
Prefer labels to points: a label is found in the window as it is when the
command runs, so one call can do a whole form, a drop-down's choice and
rows that move. A control with no name of its own goes by the text beside
it or just above it. A click on a list row that is not on screen scrolls
the list to it. A label that isn't in the focused window is found in the
other window on your workspace that has it, which then takes the focus.
With no label, a role names the one control of it (`fill text …`). When several controls fit a label, the error lists them:
click the one you mean by its point. Take a `shot` (and Read it) only when `view` says the window has
no tree (X11, Electron, Zed), or when you need a picture. A `shot` shows
your seat's view, including windows off the user's screen.

When a command fails with "seat N is paused", the user switched your seat
off (the robot in the bar). Stop, tell the user, and wait. Only the user's
click switches it on again, and `misu-ai-browser` stops with it.

Which apps you can drive:
- The user's apps (and the ones systemd or D-Bus started) never see your
  seat. You see them in shots, but you can't operate them. Open the apps you
  need yourself.
- What you open sees your seat and the user's, so they can work in it too.
  Apps that take every seat (Qt, GTK 4) get your input. Apps that keep one
  seat keep the first or the last. The first is the user's (Brave,
  Chromium, Electron), so you can't drive them. The last is yours (Zed).
  The user's input then reaches the app through your seat, so your pointer
  may move while they work.
- A file dialog (Open, Save) that your app opens shows over it and takes
  your input. Type the full path into its name field and press Enter. A
  click on Save can close only the path's completion popup.
- X11 apps through xwayland-satellite have one seat: use native Wayland ones.
- Single-instance apps (Zed, Brave, Nautilus) can send your request to the
  user's running process, which then opens the window as the user's. Start
  a separate instance (its own profile, a `--new` flag) or another app.
  Keep away from the user's windows.

Over SSH, import the session's environment first:
`export $(systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|WM_SOCK|DISPLAY)=')`.
