# misu-ai-editor task: what is in effect, and how to measure a change

`misu-ai-editor task "TASK"` hands a Zed task to a small clean agent: one prompt
for every model, `modules/wm/skills/misu-ai-editor/task.md` with the skill from
its first heading on, run by `modules/wm/ai/misu-ai-editor-task.mjs` in Claude
(Haiku, the default) or Codex (`--model luna`). This file says what makes it
cheap and reliable, why the tool works as it does, and how to measure a
change. Git history keeps the rounds that led here.

## Where it stands

All 9 tasks × 2, through the same command, 2026-11-25 (Haiku two runs,
Luna one):

| per run | Haiku | Luna |
|---|---:|---:|
| Passed | 18/18 | 18/18 |
| Tokens in (cache reads) | 295k (90%) | 566k (87%) |
| Tokens out | 8k | 5k |
| Turns | 51.5 | 48 |
| Commands (failed) | 18.5 (0) | 30 (1) |
| Cost | $0.010 | $0.015 (API prices) |
| Cost index (without first writes) | 102.2k (78.5k) | 145.7k (145.7k) |
| Worst attempt, tokens in | 35k | 59k |
| Wrong RESULT lines · windows left | 0 · 0 | 0 · 0 |

Haiku is the default and the reference for every change. Codex is told
which commands stand for Claude's Grep, Read and Edit (`rg -n`, `sed -n`,
its patch tool): told only "your shell and patch tools", Luna never
searched and failed show-def both times. It opens the project before
looking, and once reported a project opened as the definition shown.

## The command

The browser's command, for Zed (`test/browser-eval/OPTIMIZATIONS.md`):

1. **A fixed, cached prefix**: the task agent's prompt, the skill and the tools,
   the same on every call; the first call in an hour writes it to the
   1-hour cache, the rest read it. The cache stamp is keyed on everything
   sent but the task and the folder: keyed on the prompt alone, a tool
   change left every spaced call writing the new prefix again.
2. **A clean session** from an empty folder: no git status, CLAUDE.md,
   connectors, hooks or memory. The caller's folder comes with `--add-dir`,
   and the task names it.
3. **Four tools** in Claude: Bash for the `misu-ai-*` commands only, and
   Read, Edit and Grep (Write and Glob went unused in 36 attempts).
4. **What Zed shows, handed over first** (`misu-ai-editor state` in the task):
   agents stopped reopening what was open (second-window 3.5 → 2 turns;
   Luna's own state calls 36 → 2 a run).
5. **Low effort**, and exit status 1 when it failed or said so.

Against a whole Claude Code running misu-ai-editor itself, 1–4 cut the cost
index 80% at the same 18/18. Spaced a few minutes apart, as real calls
are, four tasks cost 36.5k against 125.2k.

It was the command misu-zed, with a skill of its own for callers; merged
into the tool as `task`, with one skill, it costs the same (cost index
−3.8%, within the 11% spread; 18/18 twice, 2026-11-25).

## The tool

- **Receipts.** Each command ends with `ok: …` and exit 0, or says what is
  missing and what to run. With them and `split`, `close` and `quit` as
  commands, passes went from 3/21 to 27/27 and screenshots from 36 a run
  to 0.
- **Short output**: tabs relative to their project; every later turn
  rereads it.
- **The description is the usage**, and names the wrappers to leave out
  (`cd`, `ls`, `echo $?`): denied chains went from 7 in 54 attempts to 0.
- `--help` prints its own usage instead of passing the flag to Zed.

## Tried and dropped

- Luna's own worker (typed tools over the Codex App Server): replaced by
  the same task prompt in Codex.
- Telling the agent in the skill not to reopen what is open: handing it
  Zed's state did it.
- Haiku's `zed_sequence` MCP prototype ran existing Zed commands and
  returned receipts and final editor state. One host batch of two
  attempts each on side-by-side, second-window, and review passed 6/6
  with Bash and 6/6 with MCP. The traces recorded six Bash calls versus
  seven MCP calls, each executing one Zed command. Turns rose from 19 to
  21 and the cost index excluding first writes rose from 31.1k to 35.5k.
  Batch wall time fell from 79 to 66 s. Neither mode left windows open
  or misreported an outcome. The prototype stayed isolated after the
  focused probe. Control 15-06-14, MCP 15-07-34 (UTC, 2026-11-28).
  A repeat in reverse order also scored 6/6 each, with six Zed calls
  each. MCP used 109k input tokens versus 113k with Bash, 20 versus
  21 turns, and 64 versus 66 s wall. On the four one-call pane and
  window attempts, MCP consistently added about 600–750 input tokens
  per attempt in the repeat. Different file-tool sequences in review
  outweighed that overhead at batch level. MCP 15-10-01, control
  15-11-05 (UTC, 2026-11-28).

## Measuring a change

As `test/browser-eval/OPTIMIZATIONS.md` (Measuring a change) sets out, with
these differences: the suite is all 9 tasks × 2, `run.mjs`'s default; runs
go one at a time (agents share seat 1's keyboard focus), about 3 minutes
each; and the cost index is judged without the first request's cache
writes ("without first writes"), which `claude -p` pays for its own
context, not the tool's.

```sh
test/editor-eval/run.mjs                          # haiku; --model luna for Codex
test/editor-eval/run.mjs --compare control=RUN,RUN variant=RUN,RUN --tasks
```

A task passes on what that Zed shows (`state --json`) and on the files,
never on the agent's word.
