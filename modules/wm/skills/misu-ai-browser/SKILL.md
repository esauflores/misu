---
name: misu-ai-browser
description: Drive your own Brave on Misu yourself, page by page, with misu-ai-browser - when you need each page in your own context (a site you are building, a page to read closely, a tab the user handed you). For a web task to get done, run `misu-web "TASK"` instead (the misu-web skill). Read this skill before the first command.
---

# The web: your own Brave

For anything in a browser, use `misu-ai-browser` (your own Brave, which the
user can watch), never the user's Brave.

```sh
misu-ai-browser open trello.com            # loads the URL in your tab on that site, or a new one
misu-ai-browser goto example.com           # load a page in the current tab (localhost:8000 is http)
misu-ai-browser form 1='Ada' 4=Large 6=on --submit=9   # a whole form: text, dropdown option, checkbox on/off, radio on ('Full name=Ada' too); then click 9
misu-ai-browser click 9                    # also --dialog=accept, --close-on-success
misu-ai-browser run 'click Customers' 'click Lin' "form 'Order number=42' --submit=Send"   # steps by label, across page loads, in one call
misu-ai-browser fill 'ada@example.com' 5   # one text field (dates, times too)
misu-ai-browser select 7 'Option 2'        # a dropdown's option, by label or value
misu-ai-browser key Enter                  # also Tab, Escape, arrows, ctrl+a
misu-ai-browser drag 'text:Fix login' 'text:Done'   # a card onto a column; a slider: drag 4 --offset=DX,0
misu-ai-browser scan WORD --via="Page 2|Page 3"   # collect matches across labeled pages in one call
misu-ai-browser scroll-find Needle         # scroll a feed until the text shows
misu-ai-browser snapshot --find=Sign       # controls matching, when one you need isn't listed
misu-ai-browser text                       # all the visible text, when the output cut it short
misu-ai-browser close-tab                  # close your current tab
misu-ai-browser guide                      # the rest: more commands, frames, tabs, sign-ins, bot checks
```

Each command's output is the page as it is now: a page load prints its
numbered controls and text; an action prints the text that changed and,
when controls changed, the new (`+`) and gone (`-`) ones (all of them when
most changed). A control keeps its number until the next page load. Act
straight on that output; `snapshot` and `text` are for output that says it
was cut short. Each step is a round trip, so take few. Do a form with one `form … --submit=N`, and chain steps you
already know with `&&` (`click 3 && click 12 && click 5`). When the task or
the page tells you the labels of the next steps, even on pages still to
come, do them in one `run`: each step finds its control by label then
(`--by=WORDS` picks one of several, as in `(by "Blue mug")`), and a label
that doesn't fit stops the run there and shows that page.

Confirms are dismissed unless the action has `--dialog=accept`: put it on
the first click of the button that does what you were asked (Place order,
Pay, Buy, Book, Delete, Send).
Add `--close-on-success` to your last action to close the tab with it,
unless the user needs the tab. A click covered by a popup fails and lists
the popup's controls: close it, then retry.

Rules:
- Work only in your own tabs; never close or change the user's, and never
  run `misu-ai-browser close` (it quits the user's tabs too).
- Never click a Cloudflare or other bot check, and don't guess at sign-ins:
  ask the user to complete them in your Brave window (see `guide`).
- When a command fails with "seat 1 is paused", the user switched your seat
  off: stop, tell them, and wait.
