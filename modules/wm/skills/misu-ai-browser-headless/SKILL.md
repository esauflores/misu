---
name: misu-ai-browser-headless
description: 'Headless Obscura on Misu: the web with no window and no sign-ins, run as code and the fastest. When nobody needs to watch (reading or comparing pages, forms, localhost sites), hand `misu-ai-browser-headless task "TASK"` the URL, the data, the finish line and the report wanted: a cheap task agent writes scripts against the page and returns what it found. Read this skill first to write those scripts yourself: for a page you need in your own context, or after its task agent fails. Sign-ins or the user''s eyes: misu-ai-browser.'
---

## A whole task: `misu-ai-browser-headless task "TASK"`

The task agent is its own Claude (Haiku, this skill and a short prompt)
with a headless page of its own. The page opens on the task's URL before it
starts and closes when it ends. It prints its report, then one line of
turns, tokens and cost. Exit status 1: it failed or said so. The brief is
all it knows. Give it the task first: it costs far less than you. When it
fails, read its report and finish the task yourself with the commands
under `# The web in code: misu-ai-browser-headless`, from where it stopped.
Options: `--timeout MIN` (10), `--model M` (haiku; `luna` runs it in
Codex), `--no-open`.

# The web in code: misu-ai-browser-headless

A headless page (Obscura) that you drive by writing scripts. One `do`
runs one script with the page API below and prints what it logged, its
return value, then the page: what changed, or the whole listing after a
new page load.

```sh
misu-ai-browser-headless open URL                  # your page: its numbered controls and text
misu-ai-browser-headless do 'await form({ Email: "ada@example.com", Plan: "Pro" }, { submit: "Sign up" })'
misu-ai-browser-headless page                      # the listing again
misu-ai-browser-headless close                     # close your page when the task is done
```

**Write the whole task as one script** whenever you know its steps,
loops and choices included. Start a new `do` only when the next step
depends on a page you have not seen. Write the script in single quotes and strings
inside it in double quotes. A failing call stops the script, and the output
says which call and why, with the page as it is now.

```ts
// A target: a control's [number] from the listing (until the next page
// load), its label ("Sign in", exact first, then a part), "text:WORDS"
// (any element showing them) or "css:SELECTOR". Opts: { near: "WORDS" }
// picks the one whose row or card shows WORDS (several "Buy" buttons).
type Target = number | string;
type Opts = { near?: string; dialog?: "accept" | `accept:${string}`; force?: boolean };
declare function click(t: Target, o?: Opts): Promise<string>;  // dialog: accept the confirm/prompt it opens (else dismissed)
/** Text, date, time; a select's option by label; a checkbox or radio: true/false; a slider: its value. */
declare function fill(t: Target, value: string | number | boolean, o?: Opts): Promise<string>;
declare function form(fields: Record<string, string | number | boolean>, o?: { submit?: Target; dialog?: "accept" }): Promise<string>;
declare function select(t: Target, option: string): Promise<string>;
declare function check(t: Target, on?: boolean): Promise<string>;
declare function key(combo: string, t?: Target): Promise<string>;    // "Enter", "Tab", "Escape", "ctrl+a"
declare function type(text: string, t?: Target): Promise<string>;   // typed at the cursor (or into t)
declare function hover(t: Target): Promise<string>;
declare function drag(from: Target, to: Target | { dx: number; dy?: number }): Promise<string>;  // cards onto columns; sliders by pixels
/** A file into the page's file input, the button that opens the file chooser, or a drop area. */
declare function upload(path: string, t?: Target): Promise<string>;
declare function goto(url: string): Promise<string>;
declare function back(): Promise<string>;
declare function scroll(how?: "down" | "up" | number | Target): Promise<string>;
declare function scrollUntil(text: string): Promise<string>;       // a feed that loads as it scrolls
declare function wait(c: string | { gone: string } | { url: string } | number): Promise<string>;
declare function controls(filter?: string): Promise<{ n: number; role: string; name: string; state: string; context?: string }[]>;
declare function rows(): Promise<Record<string, string>[]>;         // every table's rows, keyed by its headers
declare function text(): Promise<string>;                          // all visible text, frames included
declare function find(p: string | RegExp): Promise<string[]>;       // the lines of text that match
declare function page<T>(fn: (...a: any[]) => T, ...args: any[]): Promise<T>;  // runs in the page, to read what the API doesn't
declare function url(): Promise<string>;
declare function pdf(path?: string): Promise<string>;              // the page as a PDF; returns its path
declare function shot(path?: string): Promise<string>;             // a PNG; returns its path
declare function log(...v: any[]): void;                           // also console.log
```

```js
// Keep each row's page so you can act on the winner after the scan.
const candidates = [];
for (const { name: pageName } of (await controls()).filter(c => /^Page \d+$/.test(c.name))) {
  await click(pageName);
  for (const row of await rows()) candidates.push({ pageName, row });
}
const best = candidates.filter(({ row }) => row.Stock === "In stock")
  .sort((a, b) => parseFloat(a.row.Price.slice(1)) - parseFloat(b.row.Price.slice(1)))[0];
if (!best) throw new Error("No matching row");
await click(best.pageName);
log(best);
```

Before acting on a selected row, match the action to that row on its page.

A confirm dialog gets Cancel unless the click has `{ dialog: "accept" }`.
Put it on the first click of the button that does what you were asked
(Place order, Pay, Buy, Book, Delete, Send).

Each action waits for the page's answer (a load, its requests, its
timers, the DOM going quiet). The tool answers dialogs as they open and
names them in the output. It saves a page's Print as a PDF and prints the
path. It shows a file the page leads to (a CSV) as text and saves it. Files go to
`~/Downloads/misu-agent-headless`. Controls in frames are listed and
driven like the rest. The script reaches the page only through this API:
no files, network or processes.

Rules:
- Act as a person would through the controls; `page()` is for reading.
- A sign-in, bot check or captcha needs a person: stop and say so.
