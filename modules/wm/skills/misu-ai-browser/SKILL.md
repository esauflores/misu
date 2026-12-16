---
name: misu-ai-browser
description: 'Web tasks in Brave: reading, comparing, forms, sign-ins, what the user must see. Your own Brave on Misu, kept signed in, which the user can watch. For a web task (forms, orders, sign-ups, reading or comparing pages, downloads) run `misu-ai-browser task "TASK"` with a complete brief (goal, URL, data, what counts as done, what to report): a cheap task agent does it and prints its report; several at once, each in a background call. Read this skill first to drive the browser yourself: for a page you need in your own context, or after its task agent fails.'
---

## A whole task: `misu-ai-browser task "TASK"`

The task agent is its own pi agent (`misu/work`, this skill and a short
prompt, nothing of your session) with its own tabs, which the user can watch. Its
page is open before it starts, and its tabs close when it ends. It prints
its report, then one line of tool calls and tokens. Exit status 1: it
failed or said so.

- **The brief is all it knows**: give exact names, amounts, choices, and
  how to tell it is done.
- **A person's step** (a sign-in, a bot check, a captcha): it stops, keeps
  that tab open, and says which. Tell the user, and run a new task when they
  finish.
- **The task agent first, then you**: it costs far less than you, so hand
  it the task first. When it fails (exit status 1, or a report that it is
  stuck; a person's step is no failure), read its report and finish the
  task yourself with the commands under `# The web: your own Brave`, from
  where it stopped.
- **Files**: it gives the path of a screenshot or a download in its report.
  To upload a file, give its full path in the brief.
- `--timeout MIN` (default 10), `--model M` (default `work`; `plan` or `deep`
  for a harder task, `deep` only with the user's approval), `--no-open` (start on a blank tab).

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
