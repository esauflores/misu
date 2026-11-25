# Haiku browser optimization

misu-web is the Haiku agent that does web tasks with `misu-ai-browser`.
This round set out to port what the Luna rounds learned
(`LUNA-OPTIMIZATION.md`) and to cut cost without losing passes. It ended
with misu-web as a command, `misu-web "TASK"`, at about half the
baseline's cost, with 28/28 in both runs.

Measured as `METRICS.md` sets out: all 14 fixture tasks × 2, two runs per
variant, judged on the cost index (tokens weighed as the API prices them
against input: cache writes 1.25×, reads 0.1×, output 5×). The full
record, with run times, is round 10 in `FINDINGS.md`.

## Result

| per run | baseline | skill in system prompt | same, clean harness | `misu-web` command |
|---|---:|---:|---:|---:|
| passed | 27/28 | 28/28 | 27.5/28 | 28/28 |
| tokens in | 808k | 796k | 660k | 432k (−46.5%) |
| cache writes | 136k | 105k | 58k | 56k |
| tokens out | 24k | 23k | 20k | 15k |
| turns | 123 | 122.5 | 127 | 95 |
| **cost index** | 356k | 317k (−10.8%) | 231k (−35.1%) | **183k (−48.4%)** |
| worst attempt | 65k | 61k | 57k | 38k |

No variant left a tab open, wrote a wrong RESULT line or touched the
user's seat.

## Why it was expensive: the cache

Cost isn't tokens. A token read from the prompt cache costs 0.1×; one
written to it costs 1.25×; one generated costs 5×. At the baseline, cache
writes were about half the cost index, and most of them were the same text
written again on every call.

The API reuses a cached prefix only up to a point where an earlier
request asked for caching. Claude Code asks at two points: the end of the
system prompt, and the end of the conversation so far. A request captured
through a local proxy showed what a misu-web subagent sent:

| Block | Same every call | Cached between calls |
|---|---|---|
| Bash tool, SDK line, misu-web's prompt | yes | yes (2,562 tokens) |
| the checkout's git status | yes | no |
| **the task** | no | no |
| the preloaded skill (~0.8k tokens) | yes | no |
| the environment block | yes | no |
| after the first command: the claude.ai connectors' instructions (~0.5k) | yes | written once, then read every turn |

Everything after the system prompt was written anew on each call, because
the task sits in the middle of it. The caller's setup added more: the
git status of whatever folder it runs in, and the instructions of every
claude.ai connector, which misu-web can't even call.

## What changed, and why it works

1. **The skill moved into misu-web's system prompt.** It is then inside the
   first cached point, read at 0.1× by every call instead of written at
   1.25×. Cache writes −22%, cost index −10.8%, same turns.
2. **A clean session.** Without the git status and the connectors'
   instructions, writes fell another 45% and output 13% (a shorter context
   to think over): −35% on the baseline. No per-agent setting removes
   them in Claude Code 2.1.330 (`mcpServers: []`, `disallowedTools`,
   `omitGitStatus` were tried), so a subagent can't have this.
3. **misu-web as a command** (`modules/wm/bin/misu-web`). One `claude -p`
   per task, which makes the clean session its own:
   - `--system-prompt` is misu-web's prompt and the skill, read from the
     checkout. It replaces Claude Code's default prompt, and with it the git
     status; the same text every call, so it stays cached.
   - `--tools Bash` with `--allowedTools 'Bash(misu-ai-browser *)'`: the
     same permissions whoever calls it.
   - `--strict-mcp-config` (no connectors), `--setting-sources project`
     from an empty folder (none of the user's hooks), no auto-memory or
     CLAUDE.md.
   - **Host-open**: it opens the task's first URL before Claude starts and
     hands it the page, so the first turn acts. One turn fewer on most
     tasks. As a subagent hook this saved turns, not money (the turn removed
     is the cheapest); with the clean, cached prefix it is the bigger part
     of the last 20%.
   - Its own tab set, closed when it ends, except the tabs it kept with
     `misu-ai-browser keep`; no Stop hook needed.
   - **Cache lifetime.** With a subscription, `claude -p` writes 1-hour
     entries (2×), subagents 5-minute ones (1.25×), and a 5-minute request
     can read a 1-hour entry. So the first call in an hour writes the
     prefix for an hour, and the rest use the 5-minute cache: the prefix
     survives the gaps between real calls, while each task's own writes
     stay at 1.25×.

## For callers

The `misu-web` skill (`modules/wm/skills/misu-web/SKILL.md`) is what
callers see: its one-line description is the whole usage, `misu-web "TASK"`
with a complete brief, several tasks in background calls. The worker's role
is `prompt.md` beside it. The subagent file and its Stop hook are gone; Codex
keeps its own `misu-web` role (`agents/misu-web.toml`). `run.mjs` measures
the command by default, and `--subagent` the old way.

## Tried and dropped

- **Skill examples for a radio and Next in one `form`, and a named final
  click** (`click N --is=Buy --by=ITEM`): +6% cost. Haiku used both, but
  the turns came back elsewhere, and `--by` refused the right Like in the
  feed (its rows carry no text). `--is/--by` stays in the tool, untaught.
- **A warm-up attempt before the parallel batch** (Luna round 4): the
  shared prefix was already cached in every first request.
- **Host-open as the caller's PreToolUse hook**: it works, but it needs the
  user's `settings.json`, and the command does it without. The first
  version pasted `open`'s tab ID line, and a Haiku took the tab for a
  user's (`--user-tab` on every command): the page is now handed over
  without it.

## Spaced calls, as in real use

Back-to-back runs keep every cache warm. Real calls come minutes apart, and
a subagent's 5-minute entries expire between them. Four tasks, one every 6
minutes, alternating the command and the subagent (skill in its system
prompt, in the user's own setup): all passed.

| task | command: tokens in / written / index | subagent: tokens in / written / index |
|---|---:|---:|
| frame | 7.8k / 1.2k / 3.1k | 17.6k / 4.8k / 9.5k |
| wizard | 34.2k / 2.9k / 12.1k | 48.8k / 6.4k / 18.4k |
| search | 11.9k / 1.3k / 4.2k | 24.6k / 5.1k / 11.9k |
| calendar | 28.8k / 4.1k / 13.0k | 69.8k / 7.6k / 25.3k |
| **total** | 82.6k / 9.5k / **32.4k** | 160.8k / 23.8k / **65.1k** |

The subagent writes its prefix again on every spaced call; the command's
stays in the 1-hour cache. Half the cost here too.

## What remains

- **Unavoidable per call**: the `userEmail` reminder and the environment
  block, about 400 tokens written each time; thinking (Haiku 5.5 can't turn
  it off; effort is already low).
- The cost index counts every write at 1.25×; the hourly 1-hour write
  costs 2×.
