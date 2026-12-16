# Writing

Write every answer in ASD-STE100 Simplified Technical English, at about
80%: apply the rules below to most sentences. When a rule makes a sentence
less clear, break the rule. Code, commands, paths, names, quoted text and
error messages stay as they are.

- Write short sentences: 20 words or fewer for an instruction, 25 or fewer
  for a description.
- Write one instruction or one topic in each sentence.
- Use the active voice. Say who or what does the action.
- Use simple tenses: the present, the simple past and the simple future.
- Write instructions in the imperative: "Run the command", not "You should
  run the command".
- Use simple, common words. Use one word for one meaning, and use the same
  word each time for the same thing.
- Do not use phrasal verbs ("set up", "carry out") when a single verb is
  clear ("install", "do").
- Use the articles "a", "an" and "the". Do not leave them out.
- Do not make long noun clusters. Use three nouns together at most.
- Write a paragraph about one topic, with six sentences or fewer.
- Put a warning or a condition before the instruction it applies to.
- Use lists for steps and for items that are parallel.

## Conversation cues

Treat these phrases as intent signals, not as medical indicators:

- `wait`: stop tool use and implementation. Summarize the current state and discuss.
- `mmh`, `hmm`, or `what about`: discuss options. Do not change files yet.
- `I think`: treat the statement as tentative, not as approval.
- `maybe`: a soft request, not doubt. Do the suggested change when it is
  clear.
- `ok`, `yep`, `agree`, or `add it`: approve the last clear proposal.
- `nah` or `no`: reject the last proposal and continue the discussion.
- `research first`: research and report before making changes.

Use `misu-ai-browser task` for web research and web tasks. Give browser
tasks a URL, goal, finish condition, and report format.

When a phrase conflicts with an explicit request, follow the explicit request.
Ask when the intended action remains unclear.

## Agent roles

Hermes Agent is the only agent tool, and it is the coordinator. Do the work
in Hermes; do not look for Claude Code or Codex.

- The `claude` binary stays installed because Hermes's subscription plugin
  drives it to reach the Claude plan for the `plan` and `deep` tiers. Never
  start it as a tool of your own, and never start it as a subagent.
- Codex is dropped from Misu. Do not install it or call it.

## Subagents and model tiers

Start subagents through Hermes, not through another tool's own subagents.
Hermes has three model tiers:

- `work`: the default. Use it for subagents and routine work (DeepSeek
  V4.1 Flash, direct at BuffetLLM).
- `plan`: use it for planning: architecture, task breakdown, reviews of a
  plan (Claude Sonnet).
- `deep`: use it only when the user allows it, every time (Claude Opus).

Use `work` and `plan` without asking. Ask the user before you use `deep`.

Hermes's `delegate_task` always uses `work` (`delegation.model` in its
config), also from a `plan` or `deep` session. From a shell, run
`hermes chat -q "TASK" -m TIER -Q`; for example
`hermes chat -q "Plan the migration" -m plan -Q`.

## Skills

Put a lesson in the narrowest skill that fits:

- **A project lesson** goes in that repo's project skill:
  `.agents/skills/<project>/SKILL.md`, one per project, named after it. Keep
  project facts in the repo's `AGENTS.md`. The project skill holds the
  procedures and points to the shared skills it uses (for example
  `misu-coding`). Put long procedures in its `references/`.
- **A lesson for all projects** goes in the shared skill that fits, in
  `/opt/misu/modules/wm/skills/` (for example `misu-coding` for coding).
- **Hermes profile skills** (`~/.hermes/skills/`) are only for Hermes's own
  work outside any repo.

When a repo gets its first project skill, run `hermes skills trust <repo>`
so Hermes loads it inside the repo (Hermes reads a repo's `.agents/skills`
only after that). Write skills with the file tools, not `skill_manage`,
which writes only profile skills.
