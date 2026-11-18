---
name: misu-agent-seat
description: Drive GUI apps on Misu through an independent wm seat, with its own focus, pointer, workspace, input and screenshots. Use when a task needs a GUI app.
---

# An independent seat

You are seat 1 (`MISU_AGENT_SEAT=1`) unless the user or whoever started you
says you have another seat; then set `MISU_AGENT_SEAT` to that number. Seats
count from 0 and seat 0 belongs to the user (the user's "first seat" is seat 0,
yours is seat 1). Check `wm msg tree` before acting. Coordinate seat allocation with other agents;
use only your assigned seat. For more concurrent seats, increase `seats` in
`~/.config/wm/config.json` and restart the session. Do not change the user's
seat or run `next-seat`. No headless output, uinput, or pointer daemon is needed.

Choose a workspace for your work before opening apps: if the user names one,
use it and keep using it for the rest of the task, every app included.
Otherwise pick the lowest-numbered workspace that `wm msg tree` shows empty and
no other seat is on (close to the user's, not far away like 9), then stay on
it. Apps open on your seat's current workspace:

```sh
misu-ai-workspace 2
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
IPC replies are JSON: check `error` and the command's exit status. Spawn replies
confirm process launch, not that an app opened a window; inspect tree afterward.

The user's apps never see your seat: you can see their windows in screenshots
but not operate them, so open every app you need to drive yourself. What you open
with `misu-ai-app open` sees your seat and the user's, so the user can work in it
too. Apps that take every seat (Qt, GTK 4) get your input; apps that keep one
seat take the user's if they keep the first (Brave and other Chromium or Electron
apps), so you cannot drive those, and yours if they keep the last (Zed).
Apps nobody's seat launched (systemd services, portals) see every seat.
X11 through xwayland-satellite has one seat: use native Wayland apps.
Single-instance apps (Zed, Brave, Nautilus) may hand your request to the
user's running process, which then opens the window as the user's; start a
separate instance (e.g. a separate profile or `--new`/user-data-dir flag) or
pick another app, and do not take over a user's existing window.

## The web: your own Brave

Hand web work to a subagent on the smallest model (Haiku): write it a
complete prompt (the goal, URLs, the data to enter, what counts as done and
what to report back; when you run several at once, a name for each, like
`web-1`, to use as `--as=web-1`), then check its report. In Claude Code that is the
`misu-web` agent (Haiku, a short prompt of its own and this skill preloaded:
a third of the tokens of a general one); elsewhere a Haiku subagent told to
use `misu-ai-browser` as below; where there are no subagents, do it
yourself. On measured web tasks Haiku succeeded as often as larger models
(`.agents/skills/browser-eval` in the Misu checkout).

For anything in a browser, use `misu-ai-browser`, never the user's Brave. It
runs Brave Origin on a separate profile per seat (`~/.cache/misu-agent-brave-N`,
kept, so sign-ins persist) with a DevTools port (9332 + seat), in a normal
window with tabs and address bar on your seat's current workspace, so the
user sees the page and can type in it. You drive it over DevTools, not your
seat's pointer (Brave takes only the user's seat): clicks, typing and keys go
in as trusted events, and screenshots work while the window is off screen.

```sh
misu-ai-browser open trello.com            # starts it; loads the URL in your tab for it or a new one
misu-ai-browser tabs                       # your tabs, * the current one (--all: every tab)
misu-ai-browser goto example.com           # load a page in the current tab (localhost:8000 is http)
misu-ai-browser back                       # also forward, reload (--hard; --resend after a sent form)
misu-ai-browser snapshot                   # its controls, frames' too, numbered: [5] combobox "Search"
misu-ai-browser snapshot --find=Sign       # only those matching; --from=301 pages on
misu-ai-browser fill 'ada@example.com' 5   # replace text field 5's text (dates, times too)
misu-ai-browser form 1='Ada' 4=Large 6=on 7=off --submit=9   # a whole form at once: text, dropdown option, checkbox on/off, radio on; then click 9
misu-ai-browser type 'hello' 5             # click control 5, then type at the cursor
misu-ai-browser select 7 'Option 2'        # a dropdown's option, by label or value
misu-ai-browser upload 8 ~/report.pdf      # a file input's files, without the file chooser
misu-ai-browser key Enter                  # also Tab, Escape, arrows, F1-F12, ctrl+a, F5, alt+left
misu-ai-browser click 9                    # or text:WORDS (a control showing them first), a CSS selector, or X,Y as in shot
misu-ai-browser hover 4                    # menus that open on hover
misu-ai-browser scroll 600                 # down 600 px; prints where the page got to
misu-ai-browser wait text:Results          # until shown; or SELECTOR, url:PART, gone:SELECTOR (10 s)
misu-ai-browser text                       # visible text, frames' too (pages of 30000 chars)
misu-ai-browser shot /tmp/page.png         # what the tab shows; its pixels are click X,Y
misu-ai-browser eval 'document.title'      # JS in the tab, as in the console (await works)
misu-ai-browser close-tab                  # close your current tab when done with it
```

Commands act on your current tab (the last you opened, went to or named
with `--tab=ID`, one of yours, whose first 4 or more characters will do). A
tab of the user's only when they handed it to you, with `--user-tab=ID`, and
never closed; another agent's never. Only when your prompt gives you a name for this
(the main agent does when it runs several web agents at once), put
`--as=NAME` on every command, so your tabs stay your own; never make one up. `close` quits the whole
Brave, the user's tabs in it too: finish with `close-tab` instead.

This list is the whole reference: no need for `help`. Fill a form with one
`form` call, submit included, rather than field by field. Chain other steps
that need no look in between into one call (`misu-ai-browser fill … 3 && misu-ai-browser
click 5`).

Commands that load a page (`open URL`, `goto`, `reload`, and an action that
leads to another page) print its controls and its other text (messages,
errors), at most 80 and 15 lines: no `snapshot` or `text` needed after them.
An action that changes the page in place prints the text lines that
appeared and went away, and says when controls appeared or went away
(`snapshot` then, for their numbers). Actions also print a tab they opened (continue there with `--tab=ID`), files downloaded
(to `~/Downloads/misu-agent-N`), a dialog. Dialogs are answered as they
open: alerts accepted, confirms and prompts dismissed unless the action has
`--dialog=accept` (`--dialog=accept:TEXT` for a prompt); between commands,
in your tabs and their frames, alerts are accepted and confirms and prompts
dismissed, and the next command says so. `fill` and `type` fail on disabled or read-only fields, and `click` on a
file input (use `upload`). A click fails,
naming the element, when something covers its target (often a consent
banner: close that first) or the click lands elsewhere; parts of the same
widget (a code editor over its text area, a player's controls) don't count.
`text:WORDS` that matched something other than exactly those words says
what it clicked. An open dialog's
controls come first in `snapshot`; elements that only act clickable show as
`clickable`. Frames' controls (consent banners, embedded forms, other sites
included) are listed under a `--- frame ---` line with where the frame is,
and numbered like the rest, so `click`, `fill` and `select` work in them;
a frame that covers the page comes first. Numbers come from the latest
snapshot (the one a page load printed counts); take a new one when an action
says controls appeared or went away. On a very large page a
snapshot may answer "still reading": run it again a few seconds later. Brave's own keys (F5,
ctrl+r, alt+left/right, ctrl+w, ctrl+t) do what they do in Brave; the
address bar takes no keys (use `goto`). "Not responding" means the tab is busy
(wait and retry) or a dialog opened after a command (`goto` clears it).
A Cloudflare bot check ("Just a moment...", "Verify you are human") often
passes by itself, and the tool waits for that; when it says the check needs
a person, ask the user to complete it in your Brave window, and never click
it yourself. When Cloudflare blocks the page outright ("Sorry, you have been
blocked"), stop and ask the user what to do; don't try to get around it.
Pages that draw only what's on screen (GitHub's code view) need a `scroll`
before `text` sees the rest; a raw file URL is quicker. Prefer a site's own
API from `eval` (`fetch` with the page's session) when there is one. When a
sign-in is needed, ask the user to sign in in that window (tell them its
workspace); sign-in popups open as bare windows, so after one, `open` the
next page so work continues in a tab.

Over SSH, import the session environment from the user's systemd manager:
`export $(systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|WM_SOCK|DISPLAY)=')`.
