---
name: misu-ai-seat
description: GUI apps on Misu, on your own wm seat (seat 1), which the user can watch. For a task in a GUI app (forms, settings, dialogs, reading what a window shows) run `misu-ai-seat task "TASK"`, where TASK is a complete brief (the app or window, the values, what counts as done, what to report): a small clean agent does it and prints its report and cost. Drive the seat yourself only when you need each screen in your own context: read this skill first. The web and code have their own skills (misu-ai-browser, misu-ai-zed).
---

## A whole task: `misu-ai-seat task "TASK"`

It runs in its own Claude (Haiku, this skill and a short prompt, nothing of
your session) on your seat, starting with the windows on your AI workspace,
and prints its report, then one line of turns, tokens and cost. Exit
status 1: it failed or said so.

- **The brief is all it knows**: the app or window, exact values, and how
  to tell it is done. To start an app, name its command.
- `--timeout MIN` (default 6), `--model M` (default haiku; `luna` runs it in
  Codex).

# Your own seat

Everything goes through `misu-ai-seat`, on seat 1 and its AI workspace
(the user opens it with Super+0 or its dot in the bar):

```sh
misu-ai-seat open foot             # start an app: an executable command, not a desktop entry
misu-ai-seat list                  # the windows on your workspace, with their IDs
misu-ai-seat focus WINDOW_ID
misu-ai-seat view [WINDOW_ID]      # the focused window as text: controls, their state, the point to click
misu-ai-seat shot                  # a screenshot of your view; prints its path
misu-ai-seat click 300 200         # also double-click X Y, move X Y, drag X1 Y1 X2 Y2
misu-ai-seat scroll 0 3 658 400    # 3 wheel steps (~70 px each) down at 658,400; negative is up
misu-ai-seat type 'hello world'
misu-ai-seat key ctrl+shift+t
misu-ai-seat key Right 50          # a key pressed 50 times (a slider's steps)
misu-ai-seat workspace             # show the AI workspace
misu-ai-seat animations off        # anything else goes to wm msg seat 1
```

Replies are JSON: check `error` and the exit status. `open` confirms the
launch, not a window: `list` afterwards.

Look with `view` before you act and after an action that changes the
window: each control's line ends with the point to click (`at X Y`), and
the text the window shows follows in reading order. A list shows only the
rows on screen: scroll, then `view` again. An open drop-down lists its
choices as rows. Take a `shot` (and Read it) only when `view` says the
window has no tree (X11, Electron, Zed) or what you need is a picture; it
shows your seat's view, windows off the user's screen too.

When a command fails with "seat 1 is paused", the user switched your seat
off (the robot in the bar): stop, tell them, and wait. Only their click
switches it back on, and `misu-ai-browser` stops with it.

Which apps you can drive:
- The user's apps (and ones systemd or D-Bus started) never see your seat:
  you see them in shots but can't operate them. Open what you need yourself.
- What you open sees your seat and the user's, so they can work in it too.
  Apps that take every seat (Qt, GTK 4) get your input. Apps that keep one
  seat take the user's if they keep the first (Brave, Chromium, Electron),
  so you can't drive them, and yours if they keep the last (Zed): the
  user's input then reaches it through your seat, so your pointer may move
  while they work.
- A file dialog (Open, Save) your app opens appears over it and takes your
  input: type the full path into its name field and press Enter (a click
  on Save may only close the path's completion popup).
- X11 apps through xwayland-satellite have one seat: use native Wayland ones.
- Single-instance apps (Zed, Brave, Nautilus) may hand your request to the
  user's running process, which opens the window as theirs: start a
  separate instance (its own profile, a `--new` flag) or another app, and
  leave the user's windows alone.

Over SSH, import the session's environment first:
`export $(systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|WM_SOCK|DISPLAY)=')`.
