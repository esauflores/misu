// misu-ai-editor task "TASK" (run by misu-ai-editor, its one command): one
// task in the agent seat's Zed (misu-ai-editor's instance), done by its own
// clean agent (task-agent.mjs), with Bash only for the misu-ai-* commands,
// and Read, Edit and Grep for the edits the task asks for (Write and Glob
// went unused in 36 attempts), in the caller's folder. What Zed shows is
// handed to it before it starts, so it opens only what is new.
//
//   misu-ai-editor task [--model M] [--effort E] [--timeout MIN] TASK…   (or the task on stdin)
//
// MISU_AI_EDITOR_TASK_TRANSCRIPT=FILE keeps the session's stream-json;
// MISU_AI_EDITOR_DIR is passed on to misu-ai-editor (the eval's own instance).
import { execFileSync } from 'node:child_process';
import { realpathSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { options, run, systemPrompt } from './task-agent.mjs';

const here = dirname(realpathSync(process.argv[1]));
const o = options('misu-ai-editor', process.argv.slice(2), { timeoutMin: 6 });
const folder = process.cwd();
let shows = '';
try { shows = execFileSync(join(here, 'misu-ai-editor'), ['state'], { encoding: 'utf8', timeout: 20000, stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { /* none */ }
o.task += `\n\nThe caller's folder: ${folder} (relative paths above are from it).\nYour Zed now shows: ${!shows || shows === 'not running' ? 'nothing (not running)' : `\n${shows}`}`;

await run('misu-ai-editor', o, {
  system: systemPrompt('misu-ai-editor'),
  tools: ['--tools', 'Bash,Read,Edit,Grep', '--allowedTools', 'Bash(misu-ai-editor *)', 'Bash(misu-ai-editor:*)', 'Bash(misu-ai-seat *)', 'Read', 'Edit', 'Grep'],
  dirs: [folder],
  codexHint: 'Run the misu-ai-* commands with your shell tool. Find code with `rg -n PATTERN FOLDER`, read it with `sed -n`, and edit it with your patch tool.',
  env: { ...process.env, MISU_AI_EDITOR_TASK: '1', MISU_AI_EDITOR_CWD: folder },
  transcript: process.env.MISU_AI_EDITOR_TASK_TRANSCRIPT,
  failOnResult: true,
});
