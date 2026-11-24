---
name: misu-agent-seat
description: Drive GUI apps on Misu through an independent wm seat, with its own focus, pointer, workspace, input and screenshots. Use when a task needs a GUI app.
---

# An independent seat

Use seat 1 and its dedicated AI workspace for every GUI app you open. The
user can open this workspace with Super+0 or its dot in the bar. Check
`wm msg tree` before acting and use the commands below for input and app
launches.

```sh
misu-ai-app open foot
misu-ai-app open nautilus
misu-ai-app list
misu-ai-app focus WINDOW_ID
misu-ai-shot /tmp/seat.png
misu-ai-pointer click 300 200
misu-ai-pointer type 'hello world'
misu-ai-pointer key ctrl+shift+t
misu-ai-pointer scroll 0 3
misu-ai-pointer drag 100 100 400 300
misu-agent-seat animations off
```

Inspect screenshots before choosing coordinates; they show this seat's view,
including windows off the user's screen. Focus windows by their IDs from tree.
`open` takes an executable command (not an app search or a desktop entry name).
IPC replies are JSON: check `error` and the command's exit status.
The user can switch your seat off at any time (the robot in the bar): then
every command fails with "seat 1 is paused", and so does `misu-ai-browser`.
Stop, tell the user, and wait: only the user's click on the bar switches it
back on. Spawn replies
confirm process launch, not that an app opened a window; inspect tree afterward.

The user's apps never see your seat: you can see their windows in screenshots
but not operate them, so open every app you need to drive yourself. What you open
with `misu-ai-app open` sees your seat and the user's, so the user can work in it
too. Apps that take every seat (Qt, GTK 4) get your input; apps that keep one
seat take the user's if they keep the first (Brave and other Chromium or Electron
apps), so you cannot drive those, and yours if they keep the last (Zed), which
the user can still work in: their input reaches it through your seat, so your
pointer may move or keys arrive while they do.
Apps nobody's seat launched (systemd services, D-Bus apps) are the user's. The
desktop portal is the exception: a file dialog (Open, Save) one of your apps
opens appears over its window and takes your input, so answer it like any
window.
X11 through xwayland-satellite has one seat: use native Wayland apps.
Single-instance apps (Zed, Brave, Nautilus) may hand your request to the
user's running process, which then opens the window as the user's. Start a
separate instance (e.g. a separate profile or `--new` flag) or pick another
app, and do not take over a user's existing window.

Two apps have skills of their own: the web goes through your own Brave (the
`misu-ai-browser` skill), code you show the user through your own Zed (the
`misu-ai-zed` skill).

Over SSH, import the session environment from the user's systemd manager:
`export $(systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|WM_SOCK|DISPLAY)=')`.
