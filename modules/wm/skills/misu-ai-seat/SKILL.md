---
name: misu-ai-seat
description: Drive GUI apps on Misu through your own wm seat (seat 1), with its own focus, pointer, keyboard, AI workspace and screenshots, using misu-ai-seat. Use when a task needs a GUI app; the web and code have their own skills (misu-ai-browser, misu-ai-zed).
---

# Your own seat

Everything goes through `misu-ai-seat`, on seat 1 and its AI workspace
(the user opens it with Super+0 or its dot in the bar):

```sh
misu-ai-seat open foot             # start an app: an executable command, not a desktop entry
misu-ai-seat list                  # windows, as JSON (wm's tree): find their IDs
misu-ai-seat focus WINDOW_ID
misu-ai-seat shot                  # a screenshot of your view; prints its path
misu-ai-seat click 300 200         # also double-click, move X Y, drag X1 Y1 X2 Y2, scroll DX DY
misu-ai-seat type 'hello world'
misu-ai-seat key ctrl+shift+t
misu-ai-seat workspace             # show the AI workspace
misu-ai-seat animations off        # anything else goes to wm msg seat 1
```

Replies are JSON: check `error` and the exit status. `open` confirms the
launch, not a window: `list` afterwards. Take a `shot` before choosing
coordinates; it shows your seat's view, windows off the user's screen too.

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
  input: answer it like any window.
- X11 apps through xwayland-satellite have one seat: use native Wayland ones.
- Single-instance apps (Zed, Brave, Nautilus) may hand your request to the
  user's running process, which opens the window as theirs: start a
  separate instance (its own profile, a `--new` flag) or another app, and
  leave the user's windows alone.

Over SSH, import the session's environment first:
`export $(systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|WM_SOCK|DISPLAY)=')`.
