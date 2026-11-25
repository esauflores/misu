# misu-ai-browser: the less common cases

`misu-ai-browser guide` prints this. The skill itself covers everyday use.

## The browser

It runs Brave Origin on a separate profile per seat
(`~/.cache/misu-agent-brave-N`, kept, so sign-ins persist) with a DevTools
port (9332 + seat), in a normal window with tabs and address bar on your
seat's current workspace, so the user sees the page and can type in it. You
drive it over DevTools, not your seat's pointer (Brave takes only the user's
seat): clicks, typing and keys go in as trusted events, and screenshots work
while the window is off screen.

## More commands

```sh
misu-ai-browser tabs                       # your tabs, * the current one (--all: every tab)
misu-ai-browser back                       # also forward, reload (--hard; --resend after a sent form)
misu-ai-browser snapshot --json --max=4000 # visible text and numbered controls as JSON
misu-ai-browser type 'hello' 5             # click control 5, then type at the cursor
misu-ai-browser upload 8 ~/report.pdf      # a file input, or a button that opens the file chooser (Upload, Browse)
misu-ai-browser upload ~/report.pdf        # no target: the page's one file input, or its drop area
misu-ai-browser drag 4 text:Done           # hold on 4, move to Done (sortable lists, cards); or X,Y
misu-ai-browser drag 6 --offset=120,0      # a slider or a map, by DX,DY pixels
misu-ai-browser pdf                        # the page as a PDF in the downloads folder (or pdf FILE)
misu-ai-browser hover 4                    # menus that open on hover
misu-ai-browser scan "Target label" --next="Next"  # follow an exact navigation label until the target appears
misu-ai-browser scan --next="Next" --until="text:Target section"  # stop on visible page text
misu-ai-browser wait text:Results          # until shown; or SELECTOR, url:PART, gone:SELECTOR (10 s)
misu-ai-browser shot /tmp/page.png         # what the tab shows; its pixels are click X,Y
misu-ai-browser eval 'document.title'      # JS in the tab, as in the console (await works)
```

`click` also takes `text:WORDS` (a control showing them first; one that
matched other words says what it clicked), a CSS selector, or X,Y as in
`shot`. `--brief` shortens automatic output; `--find=WORD` filters the
controls an action prints. `--expect=COND` (as in `wait`) on a click or
form gives one verified receipt; if it times out, check what happened
before repeating the action.

`scan` starts at the current view, stops at dialogs, repeated views or its
step limit, and leaves the last view open: only numbers from that last view
are actionable. Compare the collected rows yourself before choosing.

## Tabs and other agents

Commands act on your current tab: the last you opened, went to or named with
`--tab=ID` (one of yours; its first 4 or more characters will do). A tab of
the user's only when they handed it to you, with `--user-tab=ID`, and never
closed; another agent's never. Only when your prompt gives you a name, put
`--as=NAME` on every command, so your tabs stay your own; never make one up.

## Pages

- Dialogs are answered as they open: alerts accepted, confirms and prompts
  dismissed unless the action has `--dialog=accept` (`--dialog=accept:TEXT`
  for a prompt). Between commands the same happens, and the next command
  says so.
- Actions print a tab they opened (continue there with `--tab=ID`) and files
  downloaded (to `~/Downloads/misu-agent-N`; a small text file's lines too).
  A page's own Print is saved there as a PDF (its path printed) instead of
  opening Brave's print window.
- Frames' controls (consent banners, embedded forms, other sites) are listed
  under a `--- frame ---` line and numbered like the rest; a frame that
  covers the page comes first. An open dialog's controls come first too;
  elements that only act clickable show as `clickable`.
- `fill` and `type` fail on disabled or read-only fields, `click` on a file
  input or a button that opens the file chooser (use `upload` on either, or
  on a drop area). A click fails, naming what covers its target, when
  something does; parts of the same widget (a code editor over its text
  area) don't count.
- A very large page's snapshot may answer "still reading": run it again a
  few seconds later. "Not responding" means the tab is busy (wait and retry)
  or a dialog opened after a command (`goto` clears it).
- Brave's own keys (F5, ctrl+r, alt+left/right, ctrl+w, ctrl+t) do what they
  do in Brave; the address bar takes no keys (use `goto`).
- Pages that draw only what's on screen (GitHub's code view) need a `scroll`
  before `text` sees the rest; a raw file URL is quicker. Prefer a site's own
  API from `eval` (`fetch` with the page's session) when there is one.

## Sign-ins and bot checks

- When a sign-in is needed, ask the user to sign in in that window (tell
  them its workspace). Sign-in popups open as bare windows, so after one,
  `open` the next page so work continues in a tab. Leave that tab to them
  with `misu-ai-browser keep` (misu-web's other tabs close when it finishes).
- A Cloudflare check ("Just a moment...", "Verify you are human") often
  passes by itself, and the tool waits for that. When it says the check needs
  a person, ask the user to complete it in your Brave window; never click it
  yourself. When Cloudflare blocks the page outright ("Sorry, you have been
  blocked"), stop and ask the user what to do.

## Over SSH

Import the session environment from the user's systemd manager:
`export $(systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|WM_SOCK|DISPLAY)=')`.
