// What the misu-ai-* `task` commands share: one task done by its own clean
// pi agent (`pi --mode json`, on the `misu/work` tier by default), and its
// report printed.
//
// Clean: a fresh temporary folder (or the caller's, for the editor), with no
// context files, skills or prompt templates of the user's (-nc -ns -np), no
// saved session (--no-session) and no project trust (-na), and only the tools
// its caller allows. The skill's task.md goes after pi's own system prompt
// (its tool and environment guidance), and the task follows as the query.
// cc-safety-net, a pi extension, still loads: a dangerous command or a read
// of a secret is blocked before the tool runs.
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const here = dirname(realpathSync(new URL(import.meta.url).pathname));
const k = (n: number | null | undefined): string => n != null && n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n ?? 0);

// What a `task` command's options keep, and the task.
export type Options = { model: string; effort: string; timeout: number; noOpen: boolean; task: string };
// What a task's run needs beyond its options.
export type Run_ = { system: string; tools: string[]; hint?: string; dirs?: string[]; cwd?: string; env?: NodeJS.ProcessEnv; transcript?: string; failOnResult?: boolean; after?: () => Promise<void>; onData?: (d: Buffer) => void };
// One pi event, as far as the report needs it.
type Usage = { input?: number; cacheRead?: number; output?: number };
type Block = { type?: string; text?: string };
type Message = { role?: string; content?: Block[]; usage?: Usage; stopReason?: string; errorMessage?: string };
type Event = { type: string; message?: Message; aborted?: boolean };

// `task [--model M] [--effort E] [--no-open] [--timeout MIN] TASK…` (or the
// task on stdin). M: a pi tier alias (work, plan, deep), or a full
// `provider/model` id; E: its thinking level (off, low, medium, …).
// `open`: the command takes --no-open.
export function options(name: string, argv: string[], { timeoutMin, open = false }: { timeoutMin: number; open?: boolean }): Options {
  const args = [...argv];
  const opt = (n: string): string | undefined => { const i = args.indexOf(n); return i < 0 ? undefined : args.splice(i, 2)[1]; };
  const model = opt('--model') ?? 'work';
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
  return { model, effort, timeout, noOpen, task };
}

// The skill's task.md, then the skill from its first heading on (what
// precedes it is for callers).
export function systemPrompt(skillName: string, extra = ''): string {
  const dir = join(here, '../skills', skillName);
  const role = readFileSync(join(dir, 'task.md'), 'utf8').trim();
  const body = /^---\n[\s\S]*?\n---\n([\s\S]*)$/.exec(readFileSync(join(dir, 'SKILL.md'), 'utf8'))![1];
  return `${role}${extra}\n\n<skill name="${skillName}">\n${body.slice(body.indexOf('\n# ') + 1).trim()}\n</skill>`;
}

// The folders of the files a task names (to upload, say), with `first`: the
// shell otherwise reaches only its own empty folder.
export function namedDirs(task: string, first: string): string[] {
  const dirs = new Set([first]);
  mkdirSync(first, { recursive: true });
  for (const m of task.matchAll(/(?<![\w/:.])(~\/|\/)[^\s"'`<>|;]+/g)) {
    const path = m[0].replace(/[.,;:!?)\]]+$/, '').replace(/^~\//, process.env.HOME + '/');
    try { const d = statSync(path).isDirectory() ? path : dirname(path); if (d !== '/') dirs.add(d); } catch { /* not a file */ }
  }
  return [...dirs];
}

// Run the agent and print its report; exits with 1 if it failed (with
// `failOnResult`, also on a `RESULT: failed` line). `tools`: the pi tools it
// gets (bash, read, edit, grep); `hint`: a line before the task; `dirs`: the
// folders the query names; `cwd`: its working folder (default: an empty one);
// `after`: cleanup once it ended; `onData`: each chunk of its output, as it
// comes.
export async function run(name: string, o: Options, { system, tools, hint = '', dirs = [], cwd, env, transcript, failOnResult, after, onData }: Run_): Promise<void> {
  const { model, effort, timeout, task } = o;
  const work = mkdtempSync(join(tmpdir(), `${name}-task-`));
  const query = join(work, '.query.md');
  const prompt = join(work, '.system.md');
  const places = dirs.length ? `\n\nFolders you may use: ${dirs.join(', ')}.` : '';
  writeFileSync(query, `${hint}${places}\n\n<task>\n${task}\n</task>\n`);
  writeFileSync(prompt, system);

  // The tier alias becomes a `misu/…` name (models.json); a full
  // `provider/model` id passes through.
  const tier = model.includes('/') ? model : `misu/${model}`;
  const args = ['--mode', 'json', '--no-session', '-nc', '-ns', '-np', '-na',
    '--model', tier, '--thinking', effort, '-t', tools.join(','),
    '--append-system-prompt', prompt, `@${query}`];
  const lines: string[] = [];
  const code = await new Promise<number | null>(resolve => {
    const child = spawn('pi', args, { cwd: cwd ?? work, stdio: ['ignore', 'pipe', 'ignore'], env });
    let buf = '';
    child.stdout.on('data', (d: Buffer) => { onData?.(d); buf += d; let at; while ((at = buf.indexOf('\n')) >= 0) { lines.push(buf.slice(0, at)); buf = buf.slice(at + 1); } });
    const timer = setTimeout(() => child.kill('SIGTERM'), timeout + 60000);
    child.on('close', c => { clearTimeout(timer); if (buf) lines.push(buf); resolve(c); });
  });
  rmSync(work, { recursive: true, force: true });
  if (transcript) writeFileSync(transcript, lines.join('\n') + '\n');
  await after?.();

  const events: Event[] = lines.map(l => { try { return JSON.parse(l) as Event; } catch { return null; } }).filter((e): e is Event => e !== null);
  const finals = events.filter(e => e.type === 'message_end' && e.message?.role === 'assistant' &&
    e.message.stopReason !== 'toolUse' && e.message.stopReason !== 'pending');
  const result = finals.at(-1)?.message;
  if (!result) { console.error(`${name} task: no result (pi exited ${code})`); process.exit(1); }
  const text = (result.content ?? []).filter(b => b?.type === 'text' && typeof b.text === 'string').map(b => b.text).join('').trim();
  const t = result.usage ?? {};
  const calls = events.filter(e => e.type === 'tool_execution_start').length;
  const aborted = events.some(e => e.type === 'agent_settled' && e.aborted);
  const error = result.errorMessage || (aborted ? 'aborted' : undefined);
  console.log(text);
  console.log(`\n(${name} task: ${model} · ${calls} tool calls · ${k(t.input)} in, ${k(t.cacheRead)} cached · ${k(t.output)} out${error ? ` · ${error}` : ''})`);
  process.exit(error || code || (failOnResult && /RESULT:\s*failed/i.test(text)) ? 1 : 0);
}
