# Haiku Zed optimization

This round took what the browser round learned
(`test/browser-eval/OPTIMIZATIONS.md`) to Zed. It ends with
`misu-zed "TASK"`, a clean Haiku worker like misu-web, at a fifth of the
cost of a whole Claude Code running `misu-ai-zed` itself, with 18/18
passed in every run. The full record is in `FINDINGS.md`.

Measured as `test/browser-eval/OPTIMIZATIONS.md` (Measuring a change) sets out: all 9 tasks × 2, two
runs per variant, the same day. It is judged on the cost index: tokens
weighed as the API prices them against input (cache writes 1.25×, reads
0.1×, output 5×).

## Result

| per run (9 tasks × 2) | direct: Claude Code runs misu-ai-zed | `misu-zed` | `misu-zed`, no Write or Glob |
|---|---:|---:|---:|
| passed | 18/18 | 18/18 | 18/18 |
| tokens in | 1.31M | 310k (−76.3%) | 285k (−78.2%) |
| cache writes | 269k | 28k | 31k |
| tokens out | 14k | 7k | 7k |
| turns | 60 | 50 | 50 |
| misu-ai-zed commands | 23 | 18 | 18 |
| **cost index** | 510.8k | **99.8k (−80.5%)** | **100.2k (−80.4%)** |
| cost (reported) | $0.071 | $0.010 | $0.010 |
| worst attempt | 217k | 34k | 29k |
| run-to-run spread | 4% | 1% | 4% |
| denied · wrong RESULT · windows left | 1.5 · 0.5 · 0 | 0 · 0 · 0 | 0 · 0 · 0 |

Runs: direct `08-18-03`, `08-42-35`; misu-zed `08-26-57`, `08-40-14`;
no Write or Glob `08-46-04`, `08-48-26`.

Per attempt, tokens in and turns:

| task | direct | misu-zed (final) |
|---|---:|---:|
| show-def | 73k / 3.3 | 18k / 3 |
| edit-show | 126k / 5.8 | 25k / 4 |
| two-tabs | 48k / 2 | 12k / 2 |
| side-by-side | 48k / 2 | 12k / 2 |
| second-window | 81k / 3.5 | 12k / 2 |
| untrusted | 48k / 2 | 12k / 2 |
| review | 133k / 7.5 | 29k / 6 |
| close-tab | 48k / 2 | 12k / 2 |
| close | 48k / 2 | 12k / 2 |

## Why it was expensive

Every turn of a whole Claude Code reads its full context, about 24k
tokens: its prompt, 26–46 tools, the skills listing, the connectors'
instructions and git status. Its first request also writes about 11.7k of
that to the cache again, because the task sits in the same message as
the reminders. That write alone was half the cost index. A two-turn task
cost 48k tokens in, nearly all of it context Zed never needed.

## What changed, and why it works

1. **`misu-zed` as a command** (`modules/wm/bin/misu-zed`), the misu-web
   pattern. Each task gets its own `claude -p`:
   - `--system-prompt` is misu-zed's role (`skills/misu-zed/prompt.md`) and
     the misu-ai-zed skill, read from the checkout. It is the same text
     every call, so it stays cached: a task's first request reads about
     5k and writes about 1k.
   - Four tools: Bash, allowed only for the `misu-ai-*` commands, and
     Read, Edit and Grep. Claude Code has 26 or more. Write and Glob went
     unused in 36 attempts and were dropped: tokens in −8%, cost index
     flat (those tokens are cache reads, at 0.1×). They were kept out
     anyway, as misu-web dropped Read. Read stays: Edit needs a file read
     first.
   - `--strict-mcp-config`, and no CLAUDE.md, memory, git instructions or
     hooks. It starts in an empty folder; the caller's folder comes with
     `--add-dir`, and the task names it.
   - `--effort low`, and exit status 1 when it failed or reported a
     failure.
   - The 1-hour cache for the prefix on the first call in an hour, then the
     5-minute one, as misu-web does.
2. **What Zed shows, handed over before it starts** (the counterpart of
   misu-web's host-open): `misu-ai-zed state` goes into the task. The
   second-window task stopped reopening the open project, going from 3.5
   turns to 2. It was the one habit the description couldn't fix.
3. **Shorter misu-ai-zed output.** Tabs are listed relative to their
   project, and the receipt names the file within it (`ok: src/server.rs:9
   showing in window 1116`), not by its absolute path. Every later turn
   rereads that output.
4. From the first part of the round, kept: `--help` prints the usage,
   and the description names the wrappers (no `cd`, `ls` or `echo $?`;
   `ok:` and exit 0 mean done). Before them, 7 of 54 attempts were denied
   and ran the command again; since then, none.

Changes 1 to 4 were measured together, so the result belongs to all of
them. The transcripts show each one at work: one command per task, no
reopen, no denials.

## Spaced calls, as in real use

Real calls come minutes apart, past the 5-minute cache. Four tasks, one
call every 3 minutes, alternating misu-zed and the direct way, so each
mode's calls were 6 minutes apart (runs `08-50-54` to `09-12-58`). Then
misu-zed alone again, every 6 minutes, after the fix below (`09-13-55` to
`09-32-19`). All passed. Cost index per call:

| task | misu-zed back to back | misu-zed spaced, before the fix | misu-zed spaced, fixed | direct spaced |
|---|---:|---:|---:|---:|
| show-def | 7.2k | 6.0k | 11.4k (the hourly write) | 27.6k |
| edit-show | 7.6k | 13.2k | 7.7k | 34.7k |
| side-by-side | 4.4k | 9.6k | 4.4k | 23.8k |
| review | 11.8k | 16.8k | 13.0k | 39.1k |
| **total** | 31.0k | 45.6k | **36.5k** | 125.2k |

**The fix.** misu-zed chose the 1-hour cache from a stamp keyed on its
model and prompt, but not its tools. Once Write and Glob were dropped, the
prefix changed but the key didn't. The stamp still read as fresh, so no
call wrote the new prefix for an hour, and each spaced call wrote it
again (about 6k). The key now covers everything sent but the task and the
folder. After the fix, the first call wrote the prefix for the hour, and
the calls after it cost what they cost back to back. misu-web keys its
stamp the same way, so it has the same gap whenever its tools change.

## For callers

The `misu-zed` skill is what callers see. Its one-line description is the
whole usage: `misu-zed "TASK"` from the project's folder, with a complete
brief. The misu-ai-zed skill stays for direct use, and its description
now points to misu-zed for whole tasks. Codex gets its own `misu-zed` role
(`agents/misu-zed.toml`); it runs `misu-ai-zed state`
itself first.

When to use which: the eval's "direct" way is a fresh session, which pays
its whole setup each time. A caller's running session already has that
cached. For one command with the file and line known, running misu-ai-zed
yourself is cheapest. For finding, editing and showing, layouts, or GUI
work, misu-zed runs those turns on Haiku over a 5k context instead of the
caller's model over its whole conversation. That real-use comparison (a
long session doing it itself) isn't measured.

## What remains

- The worker's floor: about 12k tokens in for a two-turn task (the prompt,
  skill and tools read twice), most of it cache reads at 0.1×.
- Finding (show-def) and editing (edit-show, review) take a turn each for
  Grep, Read and Edit.
- misu-web's cache stamp: key it on the whole prefix, as misu-zed now
  does.
- A Luna round and variations, as the browser eval has.
