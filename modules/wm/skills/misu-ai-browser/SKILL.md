---
name: misu-ai-browser
description: Browse in your own Brave on Misu. Start immediately with `misu-ai-browser open URL --brief` for numbered controls and page text. Use `form 1='Ada' 4=on --submit=9 --brief` to fill and submit, `click N --brief` for other actions. A control keeps its number until the next page load: chain known steps with `&&`. Use `snapshot --find=WORD` when the needed control is omitted. Click read-only pickers to open them. For repeated navigation until a heading appears, use `misu-ai-browser scan --next="Next section" --until="text:Target section"`. When comparing results across labeled pages, start with `misu-ai-browser scan WORD --via="View 2|View 3"` using the observed page labels. For infinite feeds use `scroll-find WORD`. Add `--dialog=accept` to an action that opens a confirmation for the requested change. Combine a final action, known confirmation and cleanup in one call, for example `misu-ai-browser click 9 --brief --expect="text:Saved" --close-on-success`. Use a condition you can infer from the page or request. Otherwise verify the result, then run `misu-ai-browser close-tab` on each tab you opened before replying, unless the user needs the tab. Read the skill only for sign-in, downloads, shared tabs, or a command the quick start does not cover; never run `--help`.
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
misu-ai-browser scan WORD --via="Page 2|Page 3"   # collect matches across labeled pages in one call
misu-ai-browser scroll-find Needle         # scroll a feed until the text shows
misu-ai-browser snapshot --find=Sign       # controls matching, when one you need isn't listed
misu-ai-browser text                       # all the visible text, when the output cut it short
misu-ai-browser close-tab                  # close your current tab
misu-ai-browser guide                      # the rest: more commands, frames, tabs, sign-ins, bot checks
```

A page load prints the page's numbered controls and text; an action prints
what changed and, when controls changed, the current controls. A control
keeps its number until the next page load. Each step is a round trip, so take few: act on those, no
`snapshot` or `text` after them unless they were cut short. Do a form with one `form … --submit=N`, and chain steps you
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
