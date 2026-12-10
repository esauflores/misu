// misu-ai-seat task "TASK" (run by misu-ai-seat, its one command): one GUI
// task on the agent's seat, done by its own clean agent (task-agent.mjs),
// with Bash only for misu-ai-seat, and Read only for its screenshots (in
// $XDG_RUNTIME_DIR). The windows on its AI workspace are handed to it before
// it starts.
//
//   misu-ai-seat task [--model M] [--effort E] [--timeout MIN] TASK…   (or the task on stdin)
//
// MISU_AI_SEAT_TASK_TRANSCRIPT=FILE keeps the session's stream-json.
import { execFileSync } from 'node:child_process';
import { realpathSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { options, run, systemPrompt } from './task-agent.mjs';

const here = dirname(realpathSync(process.argv[1]));
const o = options('misu-ai-seat', process.argv.slice(2), { timeoutMin: 6 });
const runtime = process.env.XDG_RUNTIME_DIR ?? `/run/user/${process.getuid()}`;
const seat = process.env.MISU_AI_SEAT ?? '1';

// The windows on its AI workspace, as the task starts.
let shows = 'nothing';
try {
  const tree = JSON.parse(execFileSync('wm', ['msg', 'seat', seat, 'tree'], { encoding: 'utf8', timeout: 10000 })).result;
  const ws = tree.seats.find(s => s.id === +seat)?.workspace;
  const wins = tree.workspaces.find(w => w.id === ws)?.windows ?? [];
  if (wins.length) shows = '\n' + wins.map(w => `window ${w.id}: ${w.app_id} "${w.title}" at ${Math.round(w.x)},${Math.round(w.y)} ${Math.round(w.width)}x${Math.round(w.height)}${w.activated ? ' (focused)' : ''}`).join('\n');
  // The focused window's view too, so the agent's first turn can act: a
  // view is a turn, and each turn waits on the model.
  const first = wins.find(w => w.activated) ?? wins[0];
  if (first) {
    const view = execFileSync('python3', [join(here, 'misu-ai-seat-view.py'), String(first.id)], { encoding: 'utf8', timeout: 15000 }).trim();
    if (view) shows += `\n\n\`misu-ai-seat view ${first.id}\` now:\n${view}`;
  }
} catch { /* wm or the view not answering: the agent looks itself */ }
o.task += `\n\nYour AI workspace shows: ${shows}`;
// Read is for shots, which only a window with no tree needs (or an app the
// task opens): otherwise its definition rides along in every turn for nothing.
const shots = !/^`misu-ai-seat view/m.test(shows) || /no accessibility tree/.test(shows);

await run('misu-ai-seat', o, {
  system: systemPrompt('misu-ai-seat'),
  tools: ['--tools', shots ? 'Bash,Read' : 'Bash', '--allowedTools', 'Bash(misu-ai-seat *)', 'Bash(misu-ai-seat:*)', ...(shots ? [`Read(/${runtime}/**)`] : [])],
  dirs: shots ? [runtime] : [],
  codexHint: 'Run misu-ai-seat with your shell tool, and look at its screenshots with your image viewer.',
  env: { ...process.env, MISU_AI_SEAT_TASK: '1' },
  transcript: process.env.MISU_AI_SEAT_TASK_TRANSCRIPT,
  failOnResult: true,
});
