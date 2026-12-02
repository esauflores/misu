// misu-ai-seat task "TASK" (run by misu-ai-seat, its one command): one GUI
// task on the agent's seat, done by its own clean Claude (claude -p) or,
// with --model luna (any gpt-*), Codex (codex exec) with the same prompt,
// and its report printed.
//
// Clean, as misu-ai-browser task: from an empty folder outside git, with
// task.md and the misu-ai-seat skill from its first heading on as its whole
// system prompt, Bash allowed only for misu-ai-seat, and Read only for its
// screenshots (in $XDG_RUNTIME_DIR). The windows on its AI workspace are
// handed to it before it starts.
//
// Cache: the first call in an hour writes the shared prefix (prompt, skill,
// tools) to the 1-hour cache (2x); the others use the 5-minute one (1.25x).
//
//   misu-ai-seat task [--model M] [--effort E] [--timeout MIN] TASK…   (or the task on stdin)
//
// MISU_AI_SEAT_TASK_TRANSCRIPT=FILE keeps the session's stream-json.
import { spawn, execFileSync } from 'node:child_process';
import { noThinking } from './claude-thinking.mjs';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const here = dirname(realpathSync(process.argv[1]));
const args = process.argv.slice(2);
const opt = name => { const i = args.indexOf(name); return i < 0 ? undefined : args.splice(i, 2)[1]; };
const front = text => /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(text);
const role = readFileSync(join(here, '../skills/misu-ai-seat/task.md'), 'utf8');
const asked = opt('--model') ?? 'haiku';
const model = { luna: 'gpt-6-luna' }[asked] ?? asked;
const codex = model.startsWith('gpt-');
const effort = opt('--effort') ?? 'low';
const timeout = Number(opt('--timeout') ?? 6) * 60000;
let task = args.join(' ').trim();
if (!task && !process.stdin.isTTY) task = readFileSync(0, 'utf8').trim();
if (!task) { console.error('usage: misu-ai-seat task [--model M] [--effort E] [--timeout MIN] TASK'); process.exit(2); }

// The skill from its first heading on (what precedes it is for callers).
const skillBody = front(readFileSync(join(here, '../skills/misu-ai-seat/SKILL.md'), 'utf8'))[2];
const skill = skillBody.slice(skillBody.indexOf('\n# ') + 1).trim();
const system = `${role.trim()}\n\n<skill name="misu-ai-seat">\n${skill}\n</skill>`;
const runtime = process.env.XDG_RUNTIME_DIR ?? `/run/user/${process.getuid()}`;

// The windows on its AI workspace, as the task starts.
let shows = 'nothing';
try {
  const tree = JSON.parse(execFileSync('wm', ['msg', 'seat', process.env.MISU_AI_SEAT ?? '1', 'tree'], { encoding: 'utf8', timeout: 10000 })).result;
  const ws = tree.seats.find(s => s.id === +(process.env.MISU_AI_SEAT ?? 1))?.workspace;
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
task += `\n\nYour AI workspace shows: ${shows}`;
// Read is for shots, which only a window with no tree needs (or an app the
// task opens): otherwise its definition rides along in every turn for nothing.
const shots = !/^`misu-ai-seat view/m.test(shows) || /no accessibility tree/.test(shows);

const stateDir = join(process.env.XDG_STATE_HOME || join(process.env.HOME, '.local/state'), 'misu');
const stamp = join(stateDir, 'misu-ai-seat-task-cache.json');
let last = {};
try { last = JSON.parse(readFileSync(stamp, 'utf8')); } catch { /* none yet */ }

const work = mkdtempSync(join(tmpdir(), 'misu-seat-task-'));
const claudeArgs = ['-p', task, '--model', model, '--effort', effort, ...noThinking(), '--system-prompt', system,
  '--tools', shots ? 'Bash,Read' : 'Bash', ...(shots ? ['--add-dir', runtime] : []),
  '--allowedTools', 'Bash(misu-ai-seat *)', 'Bash(misu-ai-seat:*)', ...(shots ? [`Read(/${runtime}/**)`] : []),
  '--strict-mcp-config', '--setting-sources', 'project', '--disable-slash-commands', '--no-session-persistence',
  '--output-format', 'stream-json', '--verbose'];
const prefix = createHash('sha256').update(claudeArgs.filter(a => a !== task).join('\0')).digest('hex').slice(0, 16);
const long = last.prefix !== prefix || !(Date.now() - (last.at ?? 0) < 55 * 60000);
const ttl = process.env.CLAUDE_CODE_PROMPT_CACHE_TTL ?? (long ? '1h' : '5m');
const env = { ...process.env, MISU_AI_SEAT_TASK: '1' };
const [cmd, cmdArgs, cmdEnv] = codex
  ? (writeFileSync(join(work, '.system.md'), `${system}\n\nRun misu-ai-seat with your shell tool, and look at its screenshots with your image viewer.`),
    ['codex', ['exec', '--json', '--skip-git-repo-check', '--ephemeral', '-m', model, '-C', work, '-s', 'danger-full-access',
      '-c', `model_reasoning_effort="${effort}"`, '-c', `model_instructions_file=${JSON.stringify(join(work, '.system.md'))}`,
      '--disable', 'apps', '--disable', 'plugins', '--enable', 'skip_host_skill_discovery', '--enable', 'omit_skill_descriptions', task], env])
  : ['claude', claudeArgs, { ...env, CLAUDE_CODE_PROMPT_CACHE_TTL: ttl, CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS: '1', CLAUDE_CODE_DISABLE_AUTO_MEMORY: '1',
      CLAUDE_CODE_DISABLE_CLAUDE_MDS: '1', CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: '1' }];
const lines = [];
const code = await new Promise(resolve => {
  const child = spawn(cmd, cmdArgs, { cwd: work, stdio: ['ignore', 'pipe', codex ? 'ignore' : 'inherit'], env: cmdEnv });
  let buf = '';
  child.stdout.on('data', d => { buf += d; let at; while ((at = buf.indexOf('\n')) >= 0) { lines.push(buf.slice(0, at)); buf = buf.slice(at + 1); } });
  const timer = setTimeout(() => child.kill('SIGTERM'), timeout);
  child.on('close', c => { clearTimeout(timer); if (buf) lines.push(buf); resolve(c); });
});
rmSync(work, { recursive: true, force: true });
if (process.env.MISU_AI_SEAT_TASK_TRANSCRIPT) writeFileSync(process.env.MISU_AI_SEAT_TASK_TRANSCRIPT, lines.join('\n') + '\n');

const events = lines.map(l => { try { return JSON.parse(l); } catch { return null; } }).filter(Boolean);
const k = n => n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n ?? 0);
if (codex) {
  const turns = events.filter(e => e.type === 'turn.completed');
  const failed = events.findLast(e => e.type === 'turn.failed' || e.type === 'error');
  const text = events.filter(e => e.type === 'item.completed' && e.item?.type === 'agent_message').at(-1)?.item.text ?? '';
  if (!turns.length) { console.error(`misu-ai-seat task: no result (codex exited ${code})${failed ? `: ${failed.error?.message ?? failed.message}` : ''}`); process.exit(1); }
  const add = key => turns.reduce((a, t) => a + (t.usage?.[key] ?? 0), 0);
  const [input, cached, output] = ['input_tokens', 'cached_input_tokens', 'output_tokens'].map(add);
  const price = { 'gpt-6-luna': [0.10, 0.01, 0.50] }[model];
  const commands = events.filter(e => e.type === 'item.completed' && e.item?.type === 'command_execution').length;
  console.log(text.trim());
  console.log(`\n(misu-ai-seat task: ${model} · ${commands} commands · ${k(input)} in, ${k(cached)} cached · ${k(output)} out${price ? ` · $${(((input - cached) * price[0] + cached * price[1] + output * price[2]) / 1e6).toFixed(4)} at API prices` : ''})`);
  process.exit(failed || code || /RESULT:\s*failed/i.test(text) ? 1 : 0);
}
const result = events.findLast(l => l.type === 'result');
if (!result) { console.error(`misu-ai-seat task: no result (claude exited ${code})`); process.exit(1); }
if (ttl === '1h' && !result.is_error) { mkdirSync(stateDir, { recursive: true }); writeFileSync(stamp, JSON.stringify({ prefix, at: Date.now() })); }
const u = result.usage ?? {};
const written = u.cache_creation ?? {};
console.log((result.result ?? '').trim());
console.log(`\n(misu-ai-seat task: ${result.num_turns} turns · ${k((u.input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0))} in, ${k(u.cache_read_input_tokens)} cached, written ${k(written.ephemeral_5m_input_tokens)} 5m + ${k(written.ephemeral_1h_input_tokens)} 1h · ${k(u.output_tokens)} out · $${(result.total_cost_usd ?? 0).toFixed(4)})`);
process.exit(result.is_error || /RESULT:\s*failed/i.test(result.result ?? '') ? 1 : 0);
