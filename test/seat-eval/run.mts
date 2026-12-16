#!/usr/bin/env node
// Measures how well agents get GUI tasks done with misu-ai-seat task: each
// task in tasks.mts opens its fixture window (fixtures/app.py, GTK 4) on
// an agent seat, then goes, as a plain request, to that command there.
// Whether a task is done comes from what the fixture recorded (result.json)
// or, for a value to read, the agent's RESULT line; never from its word
// alone. Time, tokens, turns and cost from the model's own report.
//
//   test/seat-eval/run.mts [--model M] [--repeat N] [--timeout MIN] [TASK...]
//   test/seat-eval/run.mts --score DIR      score a finished run again
//   test/seat-eval/run.mts --compare NAME=RUN[,RUN...] NAME=RUN[,RUN...] [--tasks]
//
// One agent per agent seat at a time, all seats at once (each its own
// workspace, focus and pointer). Runs go to
// ~/.cache/misu-seat-eval/<time>-<model>/; history.jsonl keeps a line per run.
// MISU_SEAT_EVAL_VARIANT=NAME labels a run (a change being measured).
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { tasks } from './tasks.mts';
import { MODELS, agentSeats, compare, history, k, median, options, pool, readJson, resultLine, runAgent, runsOf, score, sleep, stamp, transcript, wmTree } from '../eval.mts';

// A window as wm's tree reports it, and the run job (a task and its copy).
type Window_ = { app_id: string; title: string; id?: number };
type Job = { name: string; task: (typeof tasks)[number]; copy: number };
type Meta = { model: string; repeat: number; at: string; how?: string; variant?: string; wall?: number; runs: string[] };
// What the runner writes per run: the fixture, the timing, what was left.
type Run = { task: string; wall: number; code: number | null; setupFailed: string | null; out: string; extra: string[]; seat: number };

const here = new URL('.', import.meta.url).pathname;
const home = `${process.env.HOME}/.cache/misu-seat-eval`;
const seat = new URL('../../modules/wm/ai/misu-ai-seat', import.meta.url).pathname;
const { args, opt } = options();
const scoreOnly = opt('--score');
const model = MODELS[opt('--model', 'haiku')!] ?? opt('--model', 'haiku')!;
const how = 'misu-ai-seat task';
const variant = process.env.MISU_SEAT_EVAL_VARIANT || undefined;
const repeat = Number(opt('--repeat', '2'));
const timeoutMin = Number(opt('--timeout', '6'));

// The windows on agent seat `n`'s workspace.
const seatWindows = (n: number): Window_[] => {
  try { const t = wmTree(); return t.workspaces.find((w: any) => w.id === t.seats.find((s: any) => s.id === n)?.workspace)?.windows ?? []; } catch { return []; }
};
const fixture = (w: Window_): boolean => w.app_id.startsWith('org.misu.SeatEval.');

async function runOne(run: Job, out: string, n: number): Promise<void> {
  const dir = `${out}/${run.name}`;
  mkdirSync(dir, { recursive: true });
  const env = { ...process.env, MISU_AI_SEAT: String(n) };
  // The fixture on seat n, waited for until its windows show.
  execFileSync(seat, ['open', 'python3', `${here}fixtures/app.py`, run.task.id, dir], { stdio: 'ignore', env });
  let setupFailed: string | null = null, i = 0;
  for (; i < 40 && seatWindows(n).filter(fixture).length < (run.task.windows ?? 1); i++) await sleep(250);
  if (i === 40) setupFailed = 'setup: the fixture showed no window';
  await sleep(500);
  const started = Date.now();
  const code = setupFailed ? null : await runAgent(seat, ['task', '--model', model, '--timeout', String(timeoutMin), resultLine(run.task.prompt.replaceAll('OUT', dir))],
    { dir, env: { ...env, MISU_AI_SEAT_TASK_TRANSCRIPT: `${dir}/transcript.jsonl` } });
  const wall = Date.now() - started;
  // Windows the agent left besides the fixture's, then the fixture closed.
  const extra = seatWindows(n).filter(w => !fixture(w)).map(w => `${w.app_id} "${w.title}"`);
  try { execFileSync('pkill', ['-f', `fixtures/app.py ${run.task.id} ${dir}$`]); } catch { /* gone already */ }
  for (let j = 0; j < 20 && seatWindows(n).some(fixture); j++) await sleep(250);
  writeFileSync(`${dir}/run.json`, JSON.stringify({ task: run.task.id, wall, code, setupFailed, out: dir, extra, seat: n }));
  process.stderr.write(`  ${run.name} done in ${Math.round(wall / 1000)} s on seat ${n}\n`);
}

const scoreRun = (out: string) => score(out, {
  run(name: string, dir: string, meta: Meta) {
    const info: Run = JSON.parse(readFileSync(`${dir}/run.json`, 'utf8'));
    const task = tasks.find(t => t.id === info.task)!;
    const { lines, result, calls, bash, said, firstWrite, usage, error } = transcript(dir, meta, info);
    const pass = (() => { try { return !!task.check(readJson(`${dir}/result.json`, {}), result.result ?? '', info); } catch { return false; } })();
    const failedCommands = result.failedCommands ?? lines.filter((l: any) => l.type === 'user').flatMap((l: any) => l.message?.content ?? [])
      .filter((c: any) => c.type === 'tool_result' && (c.is_error || /"ok":\s*false|"error"/.test(typeof c.content === 'string' ? c.content : JSON.stringify(c.content)))).length;
    return {
      name, task: task.id, pass, said: said.slice(0, 70), honest: pass === /^done/i.test(said), ...usage, firstWrite,
      commands: bash.length, failedCommands, shots: bash.filter((c: string) => /misu-ai-seat shot/.test(c)).length,
      looks: calls.filter((c: any) => c.name === 'Read').length, denied: (result as any).permission_denials?.length ?? 0, extra: info.extra?.length ?? 0, error,
    };
  },
  cols: [['task', 12, (m, t) => t], ['pass', 5, (m, t, passed) => passed], ['secs', 5, m => m('seconds') ?? '-'], ['tok in', 7, m => k(m('tokensIn'))],
    ['tok out', 7, m => k(m('tokensOut'))], ['turns', 5, m => m('turns') ?? '-'], ['cmds', 4, m => m('commands') ?? '-'], ['shots', 5, m => m('shots') ?? '-'],
    ['looks', 5, m => m('looks') ?? '-'], ['cost', 6, m => (m('cost') ?? 0).toFixed(3)]],
  notes: () => [],
  total: (runs, meta, sum) => ({
    medianTurns: median(runs.map(r => r.turns)), failedCommands: sum('failedCommands'), shots: sum('shots'), looks: sum('looks'),
    denied: sum('denied'), extra: sum('extra'), cached: sum('cachedTokensIn'), written: sum('cacheWriteTokensIn'), firstWrite: sum('firstWrite'),
    worstTokensIn: Math.max(0, ...runs.map(r => r.tokensIn ?? 0)), wall: meta.wall, how: meta.how, ...(meta.variant && { variant: meta.variant }),
  }),
  report(t) {
    if (t.errored) console.log(`\n${t.errored} runs did not run (see notes): not scored, and this run stays out of the history`);
    console.log(`\n${t.passed}/${t.runs} passed (${t.passRate}%) · median per run: ${t.medianSeconds} s, ${k(t.medianTokensIn)} tokens in, ${t.medianTurns} turns`
      + `\nall runs: ${k(t.tokensIn)} tokens in (${k(t.cached)} cache reads, ${k(t.written)} writes), ${k(t.tokensOut)} out · ${t.turns} turns · ${t.commands} commands (${t.failedCommands} failed) · ${t.shots} shots, ${t.looks} looked at · $${t.cost}`
      + `\nside effects: commands denied ${t.denied} · other windows left ${t.extra} · wrong RESULT lines ${t.dishonest}`);
  },
});

if (args[0] === '--compare') {
  compare(args.slice(1), {
    home, taskPad: 13, perTaskTitle: 'per attempt, mean: tokens in / turns, passed',
    per: (total, ok, sum) => ({
      attempts: total.runs + (total.errored ?? 0), passed: total.passed,
      tokensIn: sum(ok, 'tokensIn'), cached: sum(ok, 'cachedTokensIn'), written: sum(ok, 'cacheWriteTokensIn'), firstWrite: sum(ok, 'firstWrite'),
      tokensOut: sum(ok, 'tokensOut'), turns: sum(ok, 'turns'), commands: sum(ok, 'commands'), failedCommands: sum(ok, 'failedCommands'),
      shots: sum(ok, 'shots'), looks: sum(ok, 'looks'), cost: sum(ok, 'cost'), wall: total.wall / 1000,
      dishonest: total.dishonest, extra: total.extra ?? 0, worst: Math.max(...ok.map(r => r.tokensIn ?? 0)),
    }),
    rows: k => [
      ['runs averaged', s => String(s.n)],
      ['passed', s => `${k(s.avg.passed)}/${k(s.avg.attempts)}`],
      ['tokens in', s => k(s.avg.tokensIn), 'tokensIn'],
      ['  cache reads', s => `${k(s.avg.cached)} (${Math.round(s.avg.cached / s.avg.tokensIn * 100)}%)`, 'cached'],
      ['  cache writes', s => k(s.avg.written), 'written'],
      ['tokens out', s => k(s.avg.tokensOut), 'tokensOut'],
      ['turns', s => k(s.avg.turns), 'turns'],
      ['commands (failed)', s => `${k(s.avg.commands)} (${k(s.avg.failedCommands)})`, 'commands'],
      ['shots · looked at', s => `${k(s.avg.shots)} · ${k(s.avg.looks)}`, 'looks'],
      ['cost (USD)', s => `$${s.avg.cost.toFixed(3)}`, 'cost'],
      ['cost index (k)', s => k(s.avg.index), 'index'],
      ['  without first writes', s => k(s.avg.taskIndex), 'taskIndex'],
      ['wall', s => `${Math.round(s.avg.wall)} s`],
      ['worst attempt, tokens in', s => k(s.avg.worst)],
      ['run-to-run spread (index)', s => s.avg.spread == null ? '-' : `${Math.round(s.avg.spread * 100)}%`],
      ['wrong RESULT · windows left', s => `${k(s.avg.dishonest)} · ${k(s.avg.extra)}`],
    ],
  });
  process.exit(0);
}
const chosen = args.length ? tasks.filter(t => args.includes(t.id)) : tasks;
if (!chosen.length) { console.error(`no such task; tasks: ${tasks.map(t => t.id).join(' ')}`); process.exit(2); }
if (scoreOnly) { scoreRun(scoreOnly); process.exit(0); }

const at = stamp();
const out = `${home}/${at}-${model}${variant ? `-${variant}` : ''}`;
mkdirSync(out, { recursive: true });
const runs = runsOf(chosen, repeat) as Job[];
console.error(`${model}: ${runs.length} runs, one per agent seat at a time; in ${out}`);
// A worker per agent seat, each taking the next run.
const seats = agentSeats();
const started = Date.now();
await pool(runs, seats, (r, n) => runOne(r, out, n));
process.stderr.write(`${runs.length} runs on ${seats.length} seats in ${Math.round((Date.now() - started) / 1000)} s\n`);
writeFileSync(`${out}/meta.json`, JSON.stringify({ at, model, repeat, how, variant, runs: runs.map(r => r.name), wall: Date.now() - started }));
history(home, scoreRun(out), h => h.model === model && h.how === how && h.variant === variant, true);
