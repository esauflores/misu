// What the misu-ai-* `task` commands share: one task done by its own clean
// Hermes agent (`hermes chat`, on the `work` tier by default), and its report
// printed.
//
// Clean: from an empty folder (or the caller's, for the editor), without
// Hermes's rules, SOUL.md, memory or skills (--ignore-rules), out of the
// user's session list (--source tool), with only the toolsets its caller
// allows. The skill's task.md and the skill from its first heading on open
// the query, and the task follows. Hermes asks no approvals here (--yolo):
// nobody is there to answer them.
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const here = dirname(realpathSync(new URL(import.meta.url).pathname));
const k = (n: number | null | undefined): string => n != null && n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n ?? 0);

// What a `task` command's options keep, and the task.
export type Options = { model: string; effort: string; timeout: number; noOpen: boolean; task: string };
// What a task's run needs beyond its options.
export type Run_ = { system: string; toolsets: string; hint?: string; dirs?: string[]; cwd?: string; env?: NodeJS.ProcessEnv; transcript?: string; failOnResult?: boolean; after?: () => Promise<void>; onData?: (d: Buffer) => void };
// One event of Hermes's stream-json, as far as the report needs it.
type Event = { type: string; text?: string; exit_code?: number; error?: string; tokens?: { input?: number; cache_read?: number; output?: number } };

// `task [--model M] [--effort E] [--no-open] [--timeout MIN] TASK…` (or the
// task on stdin). M: a Hermes model or tier alias (work, plan, deep); E:
// its reasoning effort. `open`: the command takes --no-open.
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
// precedes it is for callers), with `extra` lines after the role.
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
// `failOnResult`, also on a `RESULT: failed` line). `toolsets`: the Hermes
// toolsets it gets (terminal, file, vision); `hint`: a line after the system
// prompt; `dirs`: the folders the query names; `cwd`: its working folder
// (default: an empty one); `after`: cleanup once it ended; `onData`: each
// chunk of its output, as it comes.
export async function run(name: string, o: Options, { system, toolsets, hint = '', dirs = [], cwd, env, transcript, failOnResult, after, onData }: Run_): Promise<void> {
  const { model, effort, timeout, task } = o;
  const work = mkdtempSync(join(tmpdir(), `${name}-task-`));
  const query = join(work, '.query.md');
  const places = dirs.length ? `\n\nFolders you may use: ${dirs.join(', ')}.` : '';
  writeFileSync(query, `${system}\n\n${hint}${places}\n\n<task>\n${task}\n</task>\n`);

  // -Q keeps only the answer and the events. No --yolo: a one-shot session
  // gets the default single_query_mode: deny, so smart approval passes a safe
  // command and blocks a dangerous one (the agent must find another way). No
  // --run-budget either: the tier's provider may refuse it; the timer below
  // ends a run that hangs.
  const args = ['chat', '--query-file', query, '-m', model, '--reasoning', effort, '-t', toolsets,
    '--ignore-rules', '--source', 'tool', '-Q', '--format', 'stream-json'];
  const lines: string[] = [];
  const code = await new Promise<number | null>(resolve => {
    const child = spawn('hermes', args, { cwd: cwd ?? work, stdio: ['ignore', 'pipe', 'ignore'], env });
    let buf = '';
    child.stdout.on('data', (d: Buffer) => { onData?.(d); buf += d; let at; while ((at = buf.indexOf('\n')) >= 0) { lines.push(buf.slice(0, at)); buf = buf.slice(at + 1); } });
    const timer = setTimeout(() => child.kill('SIGTERM'), timeout + 60000);
    child.on('close', c => { clearTimeout(timer); if (buf) lines.push(buf); resolve(c); });
  });
  rmSync(work, { recursive: true, force: true });
  if (transcript) writeFileSync(transcript, lines.join('\n') + '\n');
  await after?.();

  const events: Event[] = lines.map(l => { try { return JSON.parse(l) as Event; } catch { return null; } }).filter((e): e is Event => e !== null);
  const result = events.findLast(e => e.type === 'result');
  if (!result) { console.error(`${name} task: no result (hermes exited ${code})`); process.exit(1); }
  const text = (result.text ?? '').trim();
  const t = result.tokens ?? {};
  const calls = events.filter(e => e.type === 'tool_use').length;
  console.log(text);
  console.log(`\n(${name} task: ${model} · ${calls} tool calls · ${k(t.input)} in, ${k(t.cache_read)} cached · ${k(t.output)} out${result.error ? ` · ${result.error}` : ''})`);
  process.exit(result.exit_code || code || (failOnResult && /RESULT:\s*failed/i.test(text)) ? 1 : 0);
}
