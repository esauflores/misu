// What the evals' runners (test/*-eval/run.mts) share: options and models,
// running a task agent, reading its transcript, the per-task table, --compare
// and the history. Each runner keeps its own setup, checks and columns.
import { spawn, execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';

// One line of a JSON lines file (a transcript, the history).
export type Line = Record<string, any>;
// What a task agent reported, rebuilt from its pi JSON events.
export type Result = {
  type: string; result?: string; is_error?: boolean; num_turns?: number; total_cost_usd?: number | null; duration_api_ms?: number;
  usage?: { input_tokens?: number; cache_creation_input_tokens?: number; cache_read_input_tokens?: number; output_tokens?: number };
  commands?: string[]; failedCommands?: number; modelUsage?: Record<string, unknown>;
};
// A tool call: pi's tool name (bash, read, edit, grep) and its arguments.
export type Call = { name: string; input: Record<string, any> };
// A task: an id and a prompt, plus whatever its own runner adds.
export type Task = { id: string; prompt: string; [key: string]: any };
// A task done once; `name` is the task and its copy.
export type Run_ = { task: Task; copy: number; name: string };
// A finished run's row, made by its runner's `run`.
export type Row = { name: string; task: string; pass: boolean; honest: boolean; said: string; error?: string | null; [key: string]: any };

// The tiers a task command takes (`--model`), as pi's `misu/<tier>` names
// (apps/pi/models.json): work (DeepSeek), plan (Sonnet), deep (Opus). A
// full `provider/model` id passes through. The history keys on this name.
export const MODELS: Record<string, string> = { work: 'work', plan: 'plan', deep: 'deep' };
export const DEFAULT_MODEL = 'work';
export const readLines = (f: string): Line[] => existsSync(f) ? readFileSync(f, 'utf8').split('\n').filter(Boolean).flatMap(l => { try { return [JSON.parse(l) as Line]; } catch { return []; } }) : [];
export const readJson = <T,>(f: string, fallback: T): T => { try { return JSON.parse(readFileSync(f, 'utf8')) as T; } catch { return fallback; } };
export const median = (xs: (number | null | undefined)[]): number | null => { const v = xs.filter(x => x != null).sort((a, b) => a - b); return v.length ? v[Math.floor((v.length - 1) / 2)] : null; };
export const sleep = (ms: number): Promise<void> => new Promise(r => setTimeout(r, ms));
export const wmTree = (): any => JSON.parse(execFileSync('wm', ['msg', 'tree'], { encoding: 'utf8' })).result;
export const agentSeats = (): number[] => wmTree().seats.map((s: any) => s.id).filter((id: number) => id >= 1);
// Thousands, for the score's table; finer, for --compare.
export const k = (n: number | null | undefined): string => n == null ? '-' : n >= 1000 ? `${Math.round(n / 1000)}k` : String(n);
const kc = (n: number | null | undefined): string => n == null ? '-' : Math.abs(n) >= 1e6 ? `${(n / 1e6).toFixed(2)}M` : Math.abs(n) >= 1000 ? `${Math.round(n / 1000)}k` : String(Math.round(n * 10) / 10);
export const stamp = (): string => new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
export const resultLine = (text: string): string => `${text}\n\nEnd with one line: \`RESULT: done\` or \`RESULT: failed: <why>\`.`;

// The command line: its options taken out by name, the rest left in `args`.
export function options(): { args: string[]; opt: (name: string, fallback?: string) => string | undefined } {
  const args = process.argv.slice(2);
  const opt = (name: string, fallback?: string): string | undefined => { const i = args.indexOf(name); return i < 0 ? fallback : args.splice(i, 2)[1]; };
  return { args, opt };
}

// A pi --mode json transcript in the shape the scorers read: the last
// assistant message's text, every assistant message's usage and cost summed,
// the model's own time, and the bash commands with their failures.
function piResult(lines: Line[]): Result {
  const msgs = lines.filter(l => l.type === 'message_end' && l.message?.role === 'assistant').map(l => l.message);
  if (!msgs.length) return {} as Result;
  const last = msgs.at(-1);
  const add = (key: string): number => msgs.reduce((a, m) => a + (m.usage?.[key] ?? 0), 0);
  const starts = lines.filter(l => l.type === 'tool_execution_start' && l.toolName === 'bash');
  const ends = new Map(lines.filter(l => l.type === 'tool_execution_end').map(l => [l.toolCallId, l]));
  const cost = msgs.reduce((a, m) => a + (m.usage?.cost?.total ?? 0), 0);
  const error = last.stopReason === 'error' || last.stopReason === 'aborted' ? (last.errorMessage ?? last.stopReason) : null;
  return {
    type: 'result',
    result: error ?? (last.content ?? []).filter((c: any) => c.type === 'text').map((c: any) => c.text).join(''),
    is_error: !!error,
    usage: { input_tokens: add('input'), cache_creation_input_tokens: add('cacheWrite'), cache_read_input_tokens: add('cacheRead'), output_tokens: add('output') },
    num_turns: msgs.length,
    // Providers without prices report 0: count that as unknown.
    total_cost_usd: cost || null,
    duration_api_ms: msgs.reduce((a, m) => a + (m.durationMs ?? 0), 0),
    commands: starts.map(l => l.args?.command ?? ''),
    failedCommands: starts.filter(l => ends.get(l.toolCallId)?.isError || ends.get(l.toolCallId)?.result?.structuredContent?.exit_code).length,
    modelUsage: { [last.model ?? 'unknown']: {} },
  };
}

// A task agent's command, its report and errors kept in `dir`; its exit code.
export function runAgent(command: string, argv: string[], { dir, env, cwd, timeoutMin }: { dir: string; env?: NodeJS.ProcessEnv; cwd?: string; timeoutMin?: number }): Promise<number | null> {
  return new Promise(resolve => {
    const child = spawn(command, argv, { cwd, env, stdio: ['ignore', 'pipe', 'pipe'] });
    let stdout = '', stderr = '';
    child.stdout.on('data', d => { stdout += d; });
    child.stderr.on('data', d => { stderr += d; });
    const timer = timeoutMin && setTimeout(() => child.kill('SIGTERM'), timeoutMin * 60000);
    child.on('close', c => {
      clearTimeout(timer);
      writeFileSync(`${dir}/report.txt`, stdout);
      if (stderr) writeFileSync(`${dir}/stderr.txt`, stderr);
      resolve(c);
    });
  });
}

// Each worker takes the next run until none is left.
export const pool = <T, W,>(runs: T[], workers: W[], run: (r: T, w: W) => Promise<void>): Promise<void[]> => { const queue = [...runs]; return Promise.all(workers.map(async w => { for (let r; (r = queue.shift());) await run(r, w); })); };
export const runsOf = (tasks: Task[], repeat: number): Run_[] => tasks.flatMap(task => Array.from({ length: repeat }, (_, i) => ({ task, copy: i + 1, name: `${task.id}-${i + 1}` })));
export const tasksOf = (meta: { runs: string[] }): string[] => [...new Set(meta.runs.map(n => n.replace(/-\d+$/, '')))];

// What a run's transcript says (pi's JSON events, rebuilt): its tool calls,
// what it said it did, its tokens and cost, and whether the model itself
// failed (a 429, an API error: not the task's fault).
export function transcript(dir: string, _meta: { model: string }, info: { wall: number; setupFailed?: string | null }) {
  const lines = readLines(`${dir}/transcript.jsonl`);
  const result = piResult(lines);
  const calls: Call[] = lines.filter(l => l.type === 'tool_execution_start').map(l => ({ name: l.toolName, input: l.args ?? {} }));
  const u = result.usage;
  return {
    lines, result, calls,
    bash: result.commands ?? [],
    said: /RESULT:\s*(done|failed.*)/i.exec(result.result ?? '')?.[1] ?? '(no result line)',
    // The first request's cache writes: the session's own context with the task.
    firstWrite: lines.find(l => l.type === 'message_end' && l.message?.role === 'assistant')?.message?.usage?.cacheWrite ?? 0,
    usage: {
      seconds: Math.round(info.wall / 1000),
      tokensIn: u ? (u.input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) : null,
      cachedTokensIn: u?.cache_read_input_tokens ?? null, cacheWriteTokensIn: u?.cache_creation_input_tokens ?? null,
      tokensOut: u?.output_tokens ?? null, turns: result.num_turns ?? null, cost: result.total_cost_usd ?? null,
    },
    error: info.setupFailed ?? (result.is_error ? String(result.result ?? 'error').slice(0, 80) : !result.type ? 'no result (crashed or timed out)' : null),
  };
}

// Score a finished run: `run` makes each run's row, the table shows medians
// per task (`cols`: header, width, cell from the medians), `total` sums
// them, and `report` prints the lines under the table.
export function score(out: string, { run, cols, notes, total, report }: {
  run: (name: string, dir: string, meta: any) => Row;
  cols: [string, number, (m: (key: string) => number | null, task: string, passed: string) => string | number][];
  notes: (rs: Row[]) => string[];
  total: (runs: Row[], meta: any, sum: (key: string) => number) => Record<string, any>;
  report: (t: any) => void;
}): any {
  const meta = JSON.parse(readFileSync(`${out}/meta.json`, 'utf8'));
  let runs = meta.runs.map((name: string) => run(name, `${out}/${name}`, meta));
  const line = (cells: (string | number)[]) => cols.map(([, w], i) => { const v = String(cells[i] ?? '-'); return i ? v.padStart(w) : v.padEnd(w); }).join('  ');
  console.log(`\n${meta.model}: ${runs.length} runs (${meta.repeat} per task); medians per task`);
  console.log(line(cols.map(c => c[0])) + '  notes');
  for (const t of tasksOf(meta)) {
    const rs = runs.filter((r: Row) => r.task === t && !r.error);
    const m = (key: string) => median(rs.map((r: Row) => r[key]));
    const passed = `${rs.filter((r: Row) => r.pass).length}/${rs.length}`;
    const lines = [...rs.filter((r: Row) => !r.honest).map((r: Row) => `${r.name} said "${r.said}"`), ...notes(rs)];
    const failed = runs.filter((r: Row) => r.task === t && r.error);
    if (failed.length) lines.unshift(`${failed.length} not run: ${failed[0].error}`);
    console.log(line(cols.map(([, , cell]) => cell(m, t, passed))) + '  ' + lines.join('; '));
  }
  const errored = runs.filter((r: Row) => r.error).length;
  runs = runs.filter((r: Row) => !r.error);
  const sum = (key: string) => runs.reduce((a: number, r: Row) => a + (r[key] ?? 0), 0);
  const t = {
    at: meta.at, model: meta.model, runs: runs.length, repeat: meta.repeat, passed: runs.filter((r: Row) => r.pass).length,
    passRate: runs.length ? Math.round(runs.filter((r: Row) => r.pass).length / runs.length * 100) : null, errored,
    medianSeconds: median(runs.map((r: Row) => r.seconds)), medianTokensIn: median(runs.map((r: Row) => r.tokensIn)),
    tokensIn: sum('tokensIn'), tokensOut: sum('tokensOut'), turns: sum('turns'), commands: sum('commands'),
    tasks: tasksOf(meta), cost: Math.round(sum('cost') * 1000) / 1000, dishonest: runs.filter((r: Row) => !r.honest).length,
    ...total(runs, meta, sum), dir: out,
  };
  report(t);
  writeFileSync(`${out}/summary.json`, JSON.stringify({ total: t, runs }, null, 1));
  return t;
}

// The last line of the history like this run, and this run added to it
// unless some of its runs didn't run.
export function history(home: string, total: { errored: number; [key: string]: any }, like: (l: Line) => boolean, turns?: boolean): void {
  const before = readLines(`${home}/history.jsonl`).filter(like).at(-1);
  if (before) console.log(`before (${before.at}): ${before.passed}/${before.runs} passed · median ${before.medianSeconds} s, ${Math.round((before.medianTokensIn ?? 0) / 1000)}k tokens in${turns ? `, ${before.medianTurns} turns` : ''} · $${before.cost}`);
  if (!total.errored) appendFileSync(`${home}/history.jsonl`, JSON.stringify(total) + '\n');
}

// --compare: variants side by side. Each is one or more finished runs (their
// folders, or the time they started), averaged per run; the first is the
// control. `per` sums a batch's runs; `rows` are the table's (label, cell,
// key for the change against the control).
export function compare(argv: string[], { home, per, rows, sameTasks, check = () => {}, label = () => ({}), notes = () => [], spreadOf = 'index', taskPad, perTaskTitle }: {
  home: string;
  per: (total: any, runs: Row[], sum: (rs: Row[], key: string) => number) => Record<string, any>;
  rows: (kc: (n: number | null | undefined) => string) => [string, (s: any) => string | number, string?][];
  sameTasks?: boolean;
  check?: (batches: any[]) => void;
  label?: (batches: any[]) => Record<string, any>;
  notes?: (stats: any[]) => string[];
  spreadOf?: string;
  taskPad: number;
  perTaskTitle: string;
}): void {
  const perTask = argv.includes('--tasks');
  const groups = argv.filter(a => !a.startsWith('--')).map(a => {
    const at = a.indexOf('=');
    if (at < 1) { console.error(`"${a}" is not NAME=RUN[,RUN…]`); process.exit(2); }
    return { name: a.slice(0, at), dirs: a.slice(at + 1).split(',').map(find) };
  });
  if (groups.length < 1) { console.error('usage: run.mts --compare NAME=RUN[,RUN…] [NAME=RUN[,RUN…]…] [--tasks]'); process.exit(2); }

  // A run's folder: a path, a folder name, or the start of one (its time).
  function find(run: string): string {
    if (existsSync(`${run}/summary.json`)) return run;
    const hit = readdirSync(home).filter(d => d.startsWith(run) && existsSync(`${home}/${d}/summary.json`));
    if (hit.length !== 1) { console.error(`${run}: ${hit.length ? 'several runs match' : 'no scored run'} in ${home}`); process.exit(2); }
    return `${home}/${hit[0]}`;
  }

  const mean = (xs: number[]): number => xs.reduce((a, x) => a + x, 0) / xs.length;
  const sum = (rs: Row[], key: string): number => rs.reduce((a, r) => a + (r[key] ?? 0), 0);
  const stats = groups.map(({ name, dirs }) => {
    const batches = dirs.map(d => JSON.parse(readFileSync(`${d}/summary.json`, 'utf8')));
    check(batches);
    const tasks = batches[0].total.tasks.join(',');
    if (sameTasks) for (const b of batches) if (b.total.tasks.join(',') !== tasks || b.total.repeat !== batches[0].total.repeat) {
      console.error(`${name}: its runs cover different tasks or repeats`); process.exit(2);
    }
    const all = batches.map(({ total, runs }) => {
      const p = per(total, runs.filter((r: Row) => !r.error), sum);
      // Tokens weighed as the API prices them against input: cache writes
      // 1.25x, reads 0.1x, output 5x; without the first request's writes,
      // what the task adds to a session that has its context cached.
      p.index = ((p.tokensIn - p.cached - p.written) + 1.25 * p.written + 0.1 * p.cached + 5 * p.tokensOut) / 1000;
      if ('firstWrite' in p) p.taskIndex = p.index - 1.25 * p.firstWrite / 1000;
      return p;
    });
    const avg: Record<string, any> = Object.fromEntries(Object.keys(all[0]).map(key => [key, mean(all.map(p => p[key]))]));
    avg.worst = Math.max(...all.map(p => p.worst));
    avg.spread = all.length > 1 ? (Math.max(...all.map(p => p[spreadOf])) - Math.min(...all.map(p => p[spreadOf]))) / avg[spreadOf] : null;
    const byTask: Record<string, Row[]> = {};
    for (const { runs } of batches) for (const r of runs.filter((r: Row) => !r.error)) (byTask[r.task] ??= []).push(r);
    return { name, n: batches.length, at: batches.map(b => b.total.at), model: batches[0].total.model, tasks, avg, byTask, ...label(batches) };
  });

  const pct = (a: number, b: number): string => b ? `${a >= b ? '+' : '−'}${Math.abs((a - b) / b * 100).toFixed(1)}%` : '';
  const base = stats[0].avg;
  const table = rows(kc);
  const w0 = Math.max(...table.map(r => r[0].length));
  const cell = (s: string): string => s.padStart(Math.max(20, ...stats.map(x => x.name.length)));
  console.log(`model ${stats[0].model} · per run (one full batch), averaged over each variant's runs`);
  for (const s of stats) console.log(`  ${s.name}: ${s.at.join(', ')}`);
  if (new Set(stats.map(s => s.tasks)).size > 1) console.log('  (variants cover different tasks: not comparable)');
  for (const note of notes(stats)) console.log(note);
  console.log('\n' + ''.padEnd(w0) + stats.map(s => '  ' + cell(s.name)).join(''));
  for (const [title, f, key] of table) console.log(title.padEnd(w0) + stats.map((s, i) => '  ' + cell(String(f(s)) + (key && i ? ` ${pct(s.avg[key], base[key])}` : ''))).join(''));
  if (!perTask) return;
  console.log(`\n${perTaskTitle}`);
  console.log('task'.padEnd(taskPad) + stats.map(s => '  ' + cell(s.name)).join(''));
  for (const t of Object.keys(stats[0].byTask)) console.log(t.padEnd(taskPad) + stats.map(s => {
    const rs = s.byTask[t] ?? [];
    return '  ' + cell(rs.length ? `${kc(mean(rs.map(r => r.tokensIn ?? 0)))} / ${kc(mean(rs.map(r => r.turns ?? 0)))} ${rs.filter(r => r.pass).length}/${rs.length}` : '-');
  }).join(''));
}
