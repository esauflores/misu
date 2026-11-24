---
name: misu-ai-browser
description: Browse in your own Brave on Misu. Start immediately with `misu-ai-browser open URL --brief` for numbered controls and page text. Use `form 1='Ada' 4=on --submit=9 --brief` to fill and submit, `click N --brief` for other actions. Use fresh numbers from action output when controls change. Use `snapshot --find=WORD` when the needed control is omitted. Click read-only pickers to open them. For repeated navigation until a heading appears, use `misu-ai-browser scan --next="Next section" --until="text:Target section"`. When comparing results across labeled pages, start with `misu-ai-browser scan WORD --via="View 2|View 3"` using the observed page labels. For infinite feeds use `scroll-find WORD`. Add `--dialog=accept` to an action that opens a confirmation for the requested change. Combine a final action, known confirmation and cleanup in one call, for example `misu-ai-browser click 9 --brief --expect="text:Saved" --close-on-success`. Use a condition you can infer from the page or request. Otherwise verify the result, then run `misu-ai-browser close-tab` on each tab you opened before replying, unless the user needs the tab. Read the skill only for sign-in, downloads, shared tabs, or a command the quick start does not cover; never run `--help`.
---

# The web: your own Brave

Use the current conversation's URL, goal and data directly. When the user
asks for delegated browser work, give `misu-web` that context and what to
report back. Give each parallel agent a distinct `--as=NAME`.

For anything in a browser, use `misu-ai-browser`, never the user's Brave. It
runs Brave Origin on a separate profile per seat (`~/.cache/misu-agent-brave-N`,
kept, so sign-ins persist) with a DevTools port (9332 + seat), in a normal
window with tabs and address bar on your seat's current workspace, so the
user sees the page and can type in it. You drive it over DevTools, not your
seat's pointer (Brave takes only the user's seat): clicks, typing and keys go
in as trusted events, and screenshots work while the window is off screen.

```sh
misu-ai-browser open trello.com            # starts it; loads the URL in your tab on that site, or a new one
misu-ai-browser tabs                       # your tabs, * the current one (--all: every tab)
misu-ai-browser goto example.com           # load a page in the current tab (localhost:8000 is http)
misu-ai-browser back                       # also forward, reload (--hard; --resend after a sent form)
misu-ai-browser snapshot                   # its controls, frames' too, numbered: [5] combobox "Search"
misu-ai-browser snapshot --find=Sign       # only those matching; --from=301 pages on
misu-ai-browser snapshot --json --max=4000 # visible text and numbered controls as JSON
misu-ai-browser fill 'ada@example.com' 5   # replace text field 5's text (dates, times too)
misu-ai-browser form 1='Ada' 4=Large 6=on 7=off --submit=9   # a whole form at once: text, dropdown option, checkbox on/off, radio on; then click 9 ('Full name=Ada': a label for a number)
misu-ai-browser type 'hello' 5             # click control 5, then type at the cursor
misu-ai-browser select 7 'Option 2'        # a dropdown's option, by label or value
misu-ai-browser upload 8 ~/report.pdf      # a file input's files, without the file chooser
misu-ai-browser key Enter                  # also Tab, Escape, arrows, F1-F12, ctrl+a, F5, alt+left
misu-ai-browser click 9                    # or text:WORDS (a control showing them first), a CSS selector, or X,Y as in shot
misu-ai-browser hover 4                    # menus that open on hover
misu-ai-browser scan "Target label" --next="Next"  # follow an exact navigation label until the target appears
misu-ai-browser scan --next="Next" --until="text:Target section"  # stop on visible page text
misu-ai-browser scan WORD --via="View 2|View 3"  # collect matches across distinct labeled views
misu-ai-browser scroll-find Needle      # scroll until the text appears and show matching controls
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

`--brief` shortens automatic page and action output. Add `--find=WORD` to filter a refresh
when you know the next label. Use `snapshot --find=WORD` when a needed
control is missing or `text --max=CHARS` for more page text.

Use scan with observed navigation labels. It starts at the current view,
stops at dialogs, repeated views or its step limit, and leaves the last view
open. Only numbers from that last view are actionable. Compare the collected
rows yourself before selecting one.

Use the output of the last command to choose the next action. When a click or
form has a known outcome, add `--expect=COND` (same conditions as `wait`) to
get one verified receipt. For the final action, add `--close-on-success` (with or without
`--expect`) if the user is done with the tab. For example, if the page indicates that saving
will show “Saved”, use `misu-ai-browser click 9 --brief --expect="text:Saved" --close-on-success`.
If verification times out, check what happened
before repeating the action. Batch known
steps with `&&` in one shell call when their targets and values are already
known. Read the result before choosing a new target after a page change. After a confirmed result, close your tab and report the
result. Keep the tab open when the user needs to interact with it.

Commands that load a page (`open URL`, `goto`, `reload`, and an action that
leads to another page) print its controls and its other text (messages,
errors), at most 80 and 15 lines: no `snapshot` or `text` needed after them.
An action that changes the page in place prints the text lines that
appeared and went away and, when controls changed, the current controls
with fresh numbers: act on those, no `snapshot` needed. Actions also print a tab they opened
(continue there with `--tab=ID`), files downloaded
(to `~/Downloads/misu-agent-N`), a dialog. Dialogs are answered as they
open: alerts accepted, confirms and prompts dismissed unless the action has
`--dialog=accept` (`--dialog=accept:TEXT` for a prompt); between commands,
in your tabs and their frames, alerts are accepted and confirms and prompts
dismissed, and the next command says so. When the user asked for the action
being confirmed, attach `--dialog=accept` to the click or form submission
that opens the confirmation. `fill` and `type` fail on disabled or read-only fields, and `click` on a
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
snapshot or automatic control list. Use a filtered snapshot if controls
changed and the action did not print the numbers you need. On a very large page a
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

The user can switch your seat off at any time (the robot in the bar): then
every command fails with "seat 1 is paused". Stop, tell the user, and wait:
only the user's click on the bar switches it back on.

Over SSH, import the session environment from the user's systemd manager:
`export $(systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|WM_SOCK|DISPLAY)=')`.
