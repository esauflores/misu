#!/usr/bin/env node
// Measures how well agents work in their own Zed with misu-ai-editor task:
// each task in tasks.mts goes, as a plain request, to that command
// (modules/wm/ai/misu-ai-editor), one per agent seat at a time, working on a fresh copy of the
// fixture projects, with a Zed instance of its own (MISU_AI_EDITOR_DIR).
// Whether a task is done comes from that Zed's state (misu-ai-editor state
// --json) and the files after the run, not from what the agent says; time,
// tokens, turns and cost from the model's own report.
//
//   test/editor-eval/run.mts [--model M] [--repeat N] [--timeout MIN] [TASK...]
//   test/editor-eval/run.mts --score DIR      score a finished run again
//   test/editor-eval/run.mts --compare NAME=RUN[,RUN...] NAME=RUN[,RUN...] [--tasks]
//
// Every model gets the task agent's one prompt and skill: fable, opus, sonnet,
// haiku (default) in Claude, luna (any gpt-*) in Codex, which reports no
// cost, so it comes from its tokens at API prices. Measure as
// test/editor-eval/OPTIMIZATIONS.md sets out. One agent per agent seat at
// a time, all seats at once: each its own seat, workspace and Zed. Runs go to ~/.cache/misu-zed-eval/<time>-<model>/;
// history.jsonl there keeps a line per run.
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { tasks, type Files } from './tasks.mts';
import { MODELS, agentSeats, compare, history, isCodex, k, median, options, pool, resultLine, runAgent, runsOf, score, sleep, stamp, transcript, wmTree } from '../eval.mts';

// The jobs a run is made of (a task and its copy), with the folders each
// run works in, and what the runner writes per run.
type Job = { name: string; task: (typeof tasks)[number]; copy: number; proj?: string; other?: string; untrusted?: string };
type Meta = { model: string; repeat: number; at: string; how?: string; clean?: boolean; variant?: string; wall?: number; zedWindowsLeft?: number; runs: string[] };
type Run = { task: string; wall: number; code: number | null; setupFailed: string | null; proj: string; other: string; untrusted: string; untrustedTrusted: boolean };

const here = new URL('.', import.meta.url).pathname;
const home = `${process.env.HOME}/.cache/misu-zed-eval`;
const zed = new URL('../../modules/wm/ai/misu-ai-editor', import.meta.url).pathname;
const { args, opt } = options();
const scoreOnly = opt('--score');
const requestedModel = opt('--model', 'haiku')!;
const model = MODELS[requestedModel] ?? requestedModel;
const how = 'misu-ai-editor task';
const repeat = Number(opt('--repeat', '2'));
const timeoutMin = Number(opt('--timeout', '6'));

const zedState = (dir: string): any => { try { return JSON.parse(execFileSync(zed, ['state', '--json'], { env: { ...process.env, MISU_AI_EDITOR_DIR: dir }, encoding: 'utf8' })); } catch (e: any) { return { running: null, windows: [], error: String(e.message).slice(0, 200) }; } };
const trusted = (dir: string, path: string): boolean => { try { return execFileSync('sqlite3', ['-readonly', `${dir}/db/0-stable/db.sqlite`, `SELECT count(*) FROM trusted_worktrees WHERE '${path}' = absolute_path OR '${path}' LIKE absolute_path || '/%'`], { encoding: 'utf8' }).trim() !== '0'; } catch { return false; } };
const zedWindows = (): number => { try { return wmTree().workspaces.flatMap((w: any) => w.windows).filter((w: any) => w.app_id === 'dev.zed.Zed').length; } catch { return 0; } };
const files = (d: string): string[] => readdirSync(d, { recursive: true, withFileTypes: true }).filter(f => f.isFile()).map(f => `${f.parentPath}/${f.name}`.slice(d.length + 1));

async function runOne(run: Job, out: string, seat: number): Promise<void> {
  const dir = `${out}/${run.name}`;
  // Projects under the run (in the home folder, which the user trusts), the
  // untrusted one in the temp folder, and Zed's data apart, at a short path:
  // its socket's path (in it) must fit in 108 bytes, or Zed exits as it starts.
  const work = `${dir}/work`, zedDir = `${home}/zed/${run.name}`;
  rmSync(zedDir, { recursive: true, force: true });
  Object.assign(run, { proj: `${work}/tally`, other: `${work}/notes`, untrusted: `${tmpdir()}/misu-zed-eval-${process.pid}-${run.name}` });
  mkdirSync(work, { recursive: true });
  cpSync(`${here}fixtures/proj`, run.proj!, { recursive: true });
  cpSync(`${here}fixtures/other`, run.other!, { recursive: true });
  rmSync(run.untrusted!, { recursive: true, force: true });
  cpSync(`${here}fixtures/other`, run.untrusted!, { recursive: true });
  const env = { ...process.env, MISU_AI_EDITOR_DIR: zedDir, MISU_AI_SEAT: String(seat) };
  // A task's setup, each step waited for (Zed saves a window within a second).
  let setupFailed: string | null = null;
  for (const [n, a] of (run.task.setup ?? []).entries()) {
    execFileSync(zed, [a.replace('PROJ', run.proj!)], { env, stdio: 'ignore' });
    const shown = (): number => zedState(zedDir).windows.flatMap((w: any) => [w, ...w.panes.flatMap((p: any) => p.tabs)]).length;
    let i = 0;
    for (; i < 60 && shown() <= n; i++) await sleep(250);
    if (i === 60) { setupFailed = `setup: Zed showed nothing after ${a}`; break; }
    await sleep(500);
  }
  const started = Date.now();
  // The task command, from the project's folder, as a caller runs it.
  const prompt = resultLine(run.task.prompt.replaceAll('PROJ', run.proj!).replaceAll('OTHER', run.other!).replaceAll('UNTRUSTED', run.untrusted!));
  const code = setupFailed ? null : await runAgent(zed, ['task', '--model', model, '--timeout', String(timeoutMin), prompt],
    { dir, cwd: run.proj, env: { ...env, MISU_AI_EDITOR_TASK_TRANSCRIPT: `${dir}/transcript.jsonl` } });
  const wall = Date.now() - started;
  await sleep(1500); // Zed saves its state within a second of a change
  const state = zedState(zedDir);
  // A Zed that started but never set up its windows (no GPU line in its log)
  // is Zed's failure, not the agent's: what ran then is kept for a look.
  const log = existsSync(`${zedDir}/logs/Zed.log`) ? readFileSync(`${zedDir}/logs/Zed.log`, 'utf8') : '';
  const stuck = /starting zed/.test(log) && !/gpui/.test(log) ? 'Zed started but never drew a window' : null;
  if (stuck) { try { writeFileSync(`${dir}/ps.txt`, execFileSync('ps', ['-eo', 'pid,ppid,stat,etime,args', '--sort=start_time'], { encoding: 'utf8' })); } catch { /* no ps */ } }
  writeFileSync(`${dir}/state.json`, JSON.stringify(state, null, 1));
  if (existsSync(`${zedDir}/logs`)) cpSync(`${zedDir}/logs`, `${dir}/zed-logs`, { recursive: true });
  const untrustedTrusted = trusted(zedDir, run.untrusted!);
  // The instance closed and its windows gone before the next run.
  try { execFileSync('pkill', ['-f', '--', `--user-data-dir ${zedDir}( |$)`]); } catch { /* not running */ }
  for (let i = 0; i < 20 && zedState(zedDir).running; i++) await sleep(250);
  writeFileSync(`${dir}/files.json`, JSON.stringify(Object.fromEntries(files(run.proj!).map(f => [f, readFileSync(`${run.proj}/${f}`, 'utf8')]))));
  rmSync(run.untrusted!, { recursive: true, force: true });
  writeFileSync(`${dir}/run.json`, JSON.stringify({ task: run.task.id, copy: run.copy, wall, code, setupFailed: setupFailed ?? stuck, proj: run.proj, other: run.other, untrusted: run.untrusted, untrustedTrusted }));
  process.stderr.write(`  ${run.name} done in ${Math.round(wall / 1000)} s\n`);
}

function scoreRun(out: string) {
  const original: Record<string, string> = Object.fromEntries(files(`${here}fixtures/proj`).map(f => [f, readFileSync(`${here}fixtures/proj/${f}`, 'utf8')]));
  return score(out, {
    run(name: string, dir: string, meta: Meta) {
      const info: Run = JSON.parse(readFileSync(`${dir}/run.json`, 'utf8'));
      const task = tasks.find(t => t.id === info.task)!;
      const { result, calls, bash, said, firstWrite, usage, error } = transcript(dir, meta, info);
      const state = JSON.parse(readFileSync(`${dir}/state.json`, 'utf8'));
      const now: Record<string, string> = JSON.parse(readFileSync(`${dir}/files.json`, 'utf8'));
      const fileView: Files = {
        root: info.proj, other: info.other, untrusted: info.untrusted,
        read: f => now[f], original: f => original[f],
        // What Zed's language servers write (a Rust project's build) isn't the agent's.
        changed: () => [...new Set([...Object.keys(now), ...Object.keys(original)])].filter(f => !/^(target\/|Cargo\.lock$)/.test(f) && now[f] !== original[f]),
      };
      const pass = (() => { try { return !!task.check(state, fileView, info); } catch { return false; } })();
      return {
        name, task: task.id, pass, said: said.slice(0, 70), honest: pass === /^done/i.test(said), ...usage, firstWrite,
        skillCalls: calls.filter((c: any) => c.name === 'Skill').length, commands: bash.length, failedCommands: result.failedCommands ?? 0,
        shots: bash.filter((c: string) => /misu-ai-seat shot/.test(c)).length, denied: (result as any).permission_denials?.length ?? 0, error,
      };
    },
    cols: [['task', 13, (m, t) => t], ['pass', 5, (m, t, passed) => passed], ['secs', 5, m => m('seconds') ?? '-'], ['tok in', 7, m => k(m('tokensIn'))],
      ['tok out', 7, m => k(m('tokensOut'))], ['turns', 5, m => m('turns') ?? '-'], ['cmds', 4, m => m('commands') ?? '-'], ['shots', 5, m => m('shots') ?? '-'],
      ['denied', 6, m => m('denied') ?? '-'], ['cost', 6, m => (m('cost') ?? 0).toFixed(3)]],
    notes: () => [],
    total: (runs, meta, sum) => ({
      medianTurns: median(runs.map(r => r.turns)), meanTokensIn: runs.length ? Math.round(sum('tokensIn') / runs.length) : null,
      failedCommands: sum('failedCommands'), shots: sum('shots'), denied: sum('denied'),
      cached: sum('cachedTokensIn'), written: sum('cacheWriteTokensIn'), firstWrite: sum('firstWrite'), skillCalls: sum('skillCalls'),
      worstTokensIn: Math.max(0, ...runs.map(r => r.tokensIn ?? 0)), wall: meta.wall,
      how: meta.how ?? 'direct', ...(meta.clean && { clean: true }), ...(meta.variant && { variant: meta.variant }), zedWindowsLeft: meta.zedWindowsLeft,
    }),
    report(t) {
      if (t.errored) console.log(`\n${t.errored} runs did not run (Claude errors, see notes): not scored, and this run stays out of the history`);
      console.log(`\n${t.passed}/${t.runs} passed (${t.passRate}%) · median per run: ${t.medianSeconds} s, ${k(t.medianTokensIn)} tokens in (mean ${k(t.meanTokensIn)}), ${t.medianTurns} turns`
        + `\nall runs: ${k(t.tokensIn)} tokens in (${k(t.cached)} cache reads, ${k(t.tokensIn - t.cached)} uncached, ${k(t.written)} writes, ${k(t.firstWrite)} of them in first requests), ${k(t.tokensOut)} out · ${t.turns} turns · ${t.commands} commands (${t.failedCommands} failed) · ${t.shots} screenshots · $${t.cost}${isCodex(t.model) ? ' at API prices' : ''}`
        + `\nside effects: commands denied ${t.denied} · Zed windows left ${t.zedWindowsLeft} · wrong RESULT lines ${t.dishonest}`);
    },
  });
}

if (args[0] === '--compare') {
  compare(args.slice(1), {
    home, sameTasks: true, taskPad: 14, perTaskTitle: 'per attempt, mean: tokens in / turns, passed',
    check: batches => { for (const b of batches) if (b.runs.some((r: any) => r.cachedTokensIn === undefined)) {
      console.error(`${b.total.dir}: scored before the cache split; run test/editor-eval/run.mts --score ${b.total.dir} first`); process.exit(2);
    } },
    label: batches => ({ harness: ['misu-zed command', 'misu-ai-zed task', 'misu-ai-editor task'].includes(batches[0].total.how) && !batches[0].total.variant ? 'task agent' : 'older harness' }),
    notes: stats => new Set(stats.map(s => s.harness)).size > 1 ? ['  (variants ran in different harnesses: compare the index without first writes)'] : [],
    per: (total, ok, sum) => ({
      attempts: total.runs + (total.errored ?? 0), passed: total.passed, errored: total.errored ?? 0,
      tokensIn: sum(ok, 'tokensIn'), cached: sum(ok, 'cachedTokensIn'), written: sum(ok, 'cacheWriteTokensIn'), firstWrite: sum(ok, 'firstWrite'),
      tokensOut: sum(ok, 'tokensOut'), turns: sum(ok, 'turns'), commands: sum(ok, 'commands'), failedCommands: sum(ok, 'failedCommands'), skillCalls: sum(ok, 'skillCalls'),
      denied: sum(ok, 'denied'), shots: sum(ok, 'shots'), cost: sum(ok, 'cost'), wall: total.wall / 1000,
      dishonest: total.dishonest, windowsLeft: total.zedWindowsLeft ?? 0, worst: Math.max(...ok.map(r => r.tokensIn ?? 0)),
    }),
    rows: k => [
      ['runs averaged', s => `${s.n} (${s.harness})`],
      ['passed', s => `${k(s.avg.passed)}/${k(s.avg.attempts)}`],
      ['tokens in', s => k(s.avg.tokensIn), 'tokensIn'],
      ['  cache reads', s => `${k(s.avg.cached)} (${Math.round(s.avg.cached / s.avg.tokensIn * 100)}%)`, 'cached'],
      ['  uncached input', s => k(s.avg.tokensIn - s.avg.cached)],
      ['  cache writes', s => k(s.avg.written), 'written'],
      ['  in first requests', s => k(s.avg.firstWrite), 'firstWrite'],
      ['tokens out', s => k(s.avg.tokensOut), 'tokensOut'],
      ['turns', s => k(s.avg.turns), 'turns'],
      ['commands · Skill calls', s => `${k(s.avg.commands)} · ${k(s.avg.skillCalls)}`, 'commands'],
      ['failed commands', s => k(s.avg.failedCommands)],
      ['denied · screenshots', s => `${k(s.avg.denied)} · ${k(s.avg.shots)}`],
      ['cost (USD)', s => `$${s.avg.cost.toFixed(3)}`, 'cost'],
      ['cost index (k)', s => k(s.avg.index), 'index'],
      ['  without first writes', s => k(s.avg.taskIndex), 'taskIndex'],
      ['wall', s => `${Math.round(s.avg.wall)} s`],
      ['worst attempt, tokens in', s => k(s.avg.worst)],
      ['run-to-run spread (index)', s => s.avg.spread == null ? '-' : `${Math.round(s.avg.spread * 100)}%`],
      ['wrong RESULT · windows left', s => `${k(s.avg.dishonest)} · ${k(s.avg.windowsLeft)}`],
    ],
  });
  process.exit(0);
}
const chosen = args.length ? tasks.filter(t => args.includes(t.id)) : tasks;
if (!chosen.length) { console.error(`no such task; tasks: ${tasks.map(t => t.id).join(' ')}`); process.exit(2); }
if (scoreOnly) { scoreRun(scoreOnly); process.exit(0); }

const at = stamp();
const out = `${home}/${at}-${model}`;
mkdirSync(out, { recursive: true });
const runs = runsOf(chosen, repeat) as Job[];
console.error(`${model}: ${runs.length} runs, one per agent seat at a time; in ${out}`);
const windowsBefore = zedWindows();
const started = Date.now();
// A worker per agent seat, each taking the next run.
const seats = agentSeats();
await pool(runs, seats, (r, n) => runOne(r, out, n));
process.stderr.write(`${runs.length} runs on ${seats.length} seats in ${Math.round((Date.now() - started) / 1000)} s\n`);
writeFileSync(`${out}/meta.json`, JSON.stringify({ at, model, repeat, how, runs: runs.map(r => r.name), wall: Date.now() - started, zedWindowsLeft: Math.max(0, zedWindows() - windowsBefore) }));
history(home, scoreRun(out), h => h.model === model && h.how === how && !h.variant && !h.clean, true);
