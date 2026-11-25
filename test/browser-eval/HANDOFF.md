# Handoff: Haiku web agents on Misu (2026-11-25)

The goal: web tasks handed to the `misu-web` subagent (Haiku driving the agent
seat's Brave with `misu-ai-browser`) pass reliably, at the fewest tokens, and
leave nothing behind (tabs, dialogs, the user's tabs touched).
`FINDINGS.md` beside this file holds what was measured, kept and dropped:
read it before changing anything below.

## The pieces

| File | What it is |
|---|---|
| `modules/wm/bin/misu-ai-browser` | The tool (Node, DevTools over the seat's Brave). Linked to `~/.local/bin`, so edits are live. |
| `modules/wm/skills/misu-ai-browser/SKILL.md` | The compact skill misu-web gets preloaded (~1.1k tokens a turn: every word costs). |
| `modules/wm/skills/misu-ai-browser/reference.md` | The rare cases, printed by `misu-ai-browser guide`. |
| `modules/wm/agents/misu-web.md` | The Claude Code subagent: Haiku at low effort, Bash only, the skill, its own short rules, the Stop hook. `misu-web.toml` is Codex's. |
| `modules/wm/bin/misu-web-stop` | misu-web's Stop hook: closes the tabs it left open when it finishes, but those marked with `misu-ai-browser keep`. |
| `test/browser-eval/` | `run.mjs` (the harness), `tasks.mjs` (14 fixture tasks), `server.mjs` (fixture server), `fixtures/`. Usage in `.agents/skills/browser-eval/SKILL.md`. |

## Running the eval

```sh
test/browser-eval/run.mjs                    # default 9 tasks × 2, Haiku
test/browser-eval/run.mjs order login frame overlay spa dialog download editor feed search wizard paged signup calendar   # full suite, 14 tasks × 2
```

- In zsh, write the task names out: a `$T` holding them is passed as one
  word ("no such task").
- Results land in `~/.cache/misu-browser-eval/<time>-<model>/<task>-<n>/`
  (`transcript.jsonl`, `commands.jsonl`); the subagent's own messages carry
  `parent_tool_use_id`.
- Compare against the baseline in `FINDINGS.md`, on 2+ full runs.

## State

- Commits `808b5b2` to `410b9aa` on `main` hold this work; nothing is pushed.
- Uncommitted: rounds 7 and 8 (see `FINDINGS.md`): the hook closing tabs
  and `keep`, the popup note, stable numbers, the post-response wait, no Read,
  `effort: low`, the skill's cut lines, `run.mjs` counting from the
  subagent's transcript, `server.mjs` clearing storage, these two files.
- Round 9 in progress: the `run` pipeline and `form`'s `N=Label=value`
  strip are in the tool, unsettled (FINDINGS: In progress). The user said not
  to commit yet.
- The rest of the uncommitted tree (`modules/games`, `modules/android`,
  `install.sh`, `README.md`, `AGENTS.md`, `wm/src`) is other work in progress:
  leave it out of these commits.

## Working with this user

- Commit only after they've seen the result and asked, every time; propose
  the message first. Messages follow the log's style: what changed, then the
  measurement in parentheses.
- Report results as tables, measured faithfully (same mode, same tasks,
  before against after).
- Haiku remains the baseline for shared browser-tool changes. Luna rounds
  tune Codex eval context and the Luna-specific browser role.
- GUI apps start only on seat 1 (`misu-ai-app open`), never from your shell.

## Next

1. Real use beyond the fixtures. Every fixture task now takes 3–7 turns and
   passes; what's left shows up on real sites: sign-ins the user completes,
   Cloudflare, consent banners, slow SPAs, very long pages. Turn each
   failure seen in real use into a fixture task (`tasks.mjs`), so the suite
   keeps finding something.
2. Parallel agents. Several misu-web agents with `--as=NAME` at once:
   - the hook checks only the sets the agent used;
   - eval runs are parallel already, but each uses its own
     `MISU_BROWSER_STATE`, not `--as`;
   - a task that hands two agents names would test this.
3. Codex has no Stop hook. If luna's leftover tabs matter (11 of 42 in the
   last run), the backstop is the guard process closing a seat's idle tabs:
   long timeout, never one waiting on the user. See `FINDINGS.md`.
0. Settle `run` first (FINDINGS: In progress): prompt, 2 runs, keep or drop.
4. Fewer turns. The research ideas in `FINDINGS.md` (Open ideas): chains of
   label steps across page loads with the caller's plan as label steps,
   then site workflow memory (needs held-out sites), a search URL template.
   Two full runs per variant, compared on tokens in and out.

## Model-specific browser prompts

`test/browser-eval/run.mjs --model haiku` uses the Haiku Bash role in
`modules/wm/agents/misu-web.md` with the preloaded browser skill.
`test/browser-eval/run.mjs --model luna` uses `luna-browser.md` beside
the harness. One Codex App Server uses the existing ChatGPT sign-in and
starts a fresh thread per fixture with a typed browser tool. The host
opens the fixture page and cleans up its tabs. Set
`EVAL_BROWSER_HOST_OPEN=0` to run without host-open.

For historical runtime comparisons, `--lean-parent` uses the former
Codex parent setup with `luna-web.toml` and `luna-base.md`.
`--main-thread` runs standalone Codex, as does the TOON experiment.
