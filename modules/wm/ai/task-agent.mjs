// What the misu-ai-* `task` commands share: one task done by its own clean
// agent, `claude -p` (Haiku by default) or, with --model luna (any gpt-*),
// `codex exec` with the same prompt, and its report printed.
//
// Clean: from an empty folder outside git, with the skill's task.md and the
// skill from its first heading on as its whole system prompt (no git status,
// no CLAUDE.md, no connectors' instructions, no hooks of yours), and only the
// tools its caller allows. Codex's shell isn't limited the way Claude's Bash
// is.
//
// Cache: the first call in an hour writes the shared prefix (prompt, skill,
// tools) to the 1-hour cache, which costs 2x; the others use the 5-minute
// cache (1.25x) and read that prefix.
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const here = dirname(realpathSync(new URL(import.meta.url).pathname));
const stateDir = join(process.env.XDG_STATE_HOME || join(process.env.HOME, '.local/state'), 'misu');
const readJson = file => { try { return JSON.parse(readFileSync(file, 'utf8')); } catch { return {}; } };
const k = n => n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n ?? 0);

// `task [--model M] [--effort E] [--no-open] [--timeout MIN] TASK…` (or the
// task on stdin). `open`: the command takes --no-open.
export function options(name, argv, { timeoutMin, open }) {
  const args = [...argv];
  const opt = n => { const i = args.indexOf(n); return i < 0 ? undefined : args.splice(i, 2)[1]; };
  const asked = opt('--model') ?? 'haiku';
  const model = { luna: 'gpt-6-luna' }[asked] ?? asked;
  const effort = opt('--effort') ?? 'low';
  const timeout = Number(opt('--timeout') ?? timeoutMin) * 60000;
  const at = args.indexOf('--no-open');
  const noOpen = open && at >= 0 && !!args.splice(at, 1);
  let task = args.join(' ').trim();
  if (!task && !process.stdin.isTTY) task = readFileSync(0, 'utf8').trim();
  if (!task) {
    console.error(`usage: ${name} task [--model M] [--effort E]${open ? ' [--no-open]' : ''} [--timeout MIN] TASK`);
    process.exit(2);
  }
  return { model, codex: model.startsWith('gpt-'), effort, timeout, noOpen, task };
}

// The skill's task.md, then the skill from its first heading on (what
// precedes it is for callers), with `extra` lines after the role.
export function systemPrompt(skillName, extra = '') {
  const dir = join(here, '../skills', skillName);
  const role = readFileSync(join(dir, 'task.md'), 'utf8').trim();
  const body = /^---\n[\s\S]*?\n---\n([\s\S]*)$/.exec(readFileSync(join(dir, 'SKILL.md'), 'utf8'))[1];
  return `${role}${extra}\n\n<skill name="${skillName}">\n${body.slice(body.indexOf('\n# ') + 1).trim()}\n</skill>`;
}

// The folders of the files a task names (to upload, say), with `first`: the
// shell otherwise reaches only its own empty folder.
export function namedDirs(task, first) {
  const dirs = new Set([first]);
  mkdirSync(first, { recursive: true });
  for (const m of task.matchAll(/(?<![\w/:.])(~\/|\/)[^\s"'`<>|;]+/g)) {
    const path = m[0].replace(/[.,;:!?)\]]+$/, '').replace(/^~\//, process.env.HOME + '/');
    try { const d = statSync(path).isDirectory() ? path : dirname(path); if (d !== '/') dirs.add(d); } catch { /* not a file */ }
  }
  return [...dirs];
}

// `claude -p` arguments for no thinking: `--thinking disabled` when this
// Claude Code takes it, else nothing. The flag is not in `claude --help`;
// the task agents cost less with it (test/browser-eval/OPTIMIZATIONS.md,
// "Thinking off"). A Claude Code without it would refuse the whole call, so
// ask it first: a wrong value fails at once, with no API call, and lists the
// values it takes. The answer is kept per install (its real path holds the
// version).
function noThinking() {
  try {
    const bin = realpathSync(execFileSync('sh', ['-c', 'command -v claude'], { encoding: 'utf8' }).trim());
    const file = join(stateDir, 'claude-thinking.json');
    const known = readJson(file);
    if (!(bin in known)) {
      const r = spawnSync(bin, ['-p', 'x', '--thinking', 'misu-probe'], { encoding: 'utf8', timeout: 20000 });
      known[bin] = /\bdisabled\b/.test(`${r.stdout}${r.stderr}`);
      mkdirSync(stateDir, { recursive: true });
      writeFileSync(file, JSON.stringify(known));
    }
    return known[bin] ? ['--thinking', 'disabled'] : [];
  } catch { return []; }
}

// Run the agent and print its report; exits with 1 if it failed (with
// `failOnResult`, also on a `RESULT: failed` line). `tools`: Claude's tool
// arguments (--tools, --allowedTools, --mcp-config…); `codexHint`: a line
// after the system prompt for Codex; `after`: cleanup once it ended;
// `onData`: each chunk of its output, as it comes.
export async function run(name, o, { system, tools, dirs = [], codexHint, env, transcript, failOnResult, after, onData }) {
  const { model, codex, effort, timeout, task } = o;
  const stamp = join(stateDir, `${name}-task-cache.json`);
  const prefix = createHash('sha256').update([model, system, ...tools].join('\0')).digest('hex').slice(0, 16);
  const last = readJson(stamp);
  const long = last.prefix !== prefix || !(Date.now() - (last.at ?? 0) < 55 * 60000);
  const ttl = process.env.CLAUDE_CODE_PROMPT_CACHE_TTL ?? (long ? '1h' : '5m');

  const work = mkdtempSync(join(tmpdir(), `${name}-task-`));
  const [cmd, cmdArgs, cmdEnv] = codex
    ? (writeFileSync(join(work, '.system.md'), `${system}\n\n${codexHint}`),
      ['codex', ['exec', '--json', '--skip-git-repo-check', '--ephemeral', '-m', model, '-C', work, '-s', 'danger-full-access',
        '-c', `model_reasoning_effort="${effort}"`, '-c', `model_instructions_file=${JSON.stringify(join(work, '.system.md'))}`,
        '--disable', 'apps', '--disable', 'plugins', '--enable', 'skip_host_skill_discovery', '--enable', 'omit_skill_descriptions', '--', task], env])
    : ['claude', ['-p', task, '--model', model, '--effort', effort, ...noThinking(), '--system-prompt', system,
      ...dirs.flatMap(d => ['--add-dir', d]), ...tools,
      '--strict-mcp-config', '--setting-sources', 'project', '--disable-slash-commands', '--no-session-persistence',
      '--output-format', 'stream-json', '--verbose'],
      { ...env, CLAUDE_CODE_PROMPT_CACHE_TTL: ttl, CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS: '1', CLAUDE_CODE_DISABLE_AUTO_MEMORY: '1',
        CLAUDE_CODE_DISABLE_CLAUDE_MDS: '1', CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: '1' }];
  const lines = [];
  const code = await new Promise(resolve => {
    const child = spawn(cmd, cmdArgs, { cwd: work, stdio: ['ignore', 'pipe', codex ? 'ignore' : 'inherit'], env: cmdEnv });
    let buf = '';
    child.stdout.on('data', d => { onData?.(d); buf += d; let at; while ((at = buf.indexOf('\n')) >= 0) { lines.push(buf.slice(0, at)); buf = buf.slice(at + 1); } });
    const timer = setTimeout(() => child.kill('SIGTERM'), timeout);
    child.on('close', c => { clearTimeout(timer); if (buf) lines.push(buf); resolve(c); });
  });
  rmSync(work, { recursive: true, force: true });
  if (transcript) writeFileSync(transcript, lines.join('\n') + '\n');
  await after?.();

  const events = lines.map(l => { try { return JSON.parse(l); } catch { return null; } }).filter(Boolean);
  const failedResult = text => failOnResult && /RESULT:\s*failed/i.test(text);
  if (codex) {
    // Codex's stream: its last message, and each turn's tokens (input
    // counting the cached ones), priced at the API's list prices.
    const turns = events.filter(e => e.type === 'turn.completed');
    const failed = events.findLast(e => e.type === 'turn.failed' || e.type === 'error');
    const text = events.filter(e => e.type === 'item.completed' && e.item?.type === 'agent_message').at(-1)?.item.text ?? '';
    if (!turns.length) { console.error(`${name} task: no result (codex exited ${code})${failed ? `: ${failed.error?.message ?? failed.message}` : ''}`); process.exit(1); }
    const add = key => turns.reduce((a, t) => a + (t.usage?.[key] ?? 0), 0);
    const [input, cached, output] = ['input_tokens', 'cached_input_tokens', 'output_tokens'].map(add);
    const price = { 'gpt-6-luna': [0.10, 0.01, 0.50] }[model];
    const commands = events.filter(e => e.type === 'item.completed' && e.item?.type === 'command_execution').length;
    console.log(text.trim());
    console.log(`\n(${name} task: ${model} · ${commands} commands · ${k(input)} in, ${k(cached)} cached · ${k(output)} out${price ? ` · $${(((input - cached) * price[0] + cached * price[1] + output * price[2]) / 1e6).toFixed(4)} at API prices` : ''})`);
    process.exit(failed || code || failedResult(text) ? 1 : 0);
  }
  const result = events.findLast(l => l.type === 'result');
  if (!result) { console.error(`${name} task: no result (claude exited ${code})`); process.exit(1); }
  if (ttl === '1h' && !result.is_error) { mkdirSync(stateDir, { recursive: true }); writeFileSync(stamp, JSON.stringify({ prefix, at: Date.now() })); }
  const u = result.usage ?? {};
  const written = u.cache_creation ?? {};
  console.log((result.result ?? '').trim());
  console.log(`\n(${name} task: ${result.num_turns} turns · ${k((u.input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0))} in, ${k(u.cache_read_input_tokens)} cached, written ${k(written.ephemeral_5m_input_tokens)} 5m + ${k(written.ephemeral_1h_input_tokens)} 1h · ${k(u.output_tokens)} out · $${(result.total_cost_usd ?? 0).toFixed(4)})`);
  process.exit(result.is_error || failedResult(result.result ?? '') ? 1 : 0);
}
