#!/usr/bin/env node
// Measures how well agents get web tasks done with misu-ai-browser task:
// each task in tasks.mjs goes, as a plain request, to that command
// (modules/wm/ai/misu-ai-browser), several at once, against a local site that
// records what they submit. Whether a task is done comes from those
// records, not from what the agent says; time, tokens and cost come from
// the model's own report, browser commands from the tool's own log.
//
//   test/browser-eval/run.mjs [--tool headless] [--model M[,M...]] [--repeat N] [-j N] [--timeout MIN] [TASK...]
//   test/browser-eval/run.mjs --score DIR      score a finished run again
//   test/browser-eval/run.mjs --compare NAME=RUN[,RUN...] NAME=RUN[,RUN...] [--tasks]
//
// Every model gets the task agent's one prompt and skill, the task's page opened
// first, its tabs closed after. M is a full model name or fable, opus,
// sonnet, haiku, luna (pinned in ../eval.mjs, so history compares like with like);
// gpt-* models run in Codex, which reports no cost, so it comes from its
// tokens at API prices. Defaults: haiku, 2 repeats, 9 agents at a time.
// Runs go to ~/.cache/misu-browser-eval/<time>-<model>/, with each agent's
// transcript; history.jsonl there keeps a line per run. EVAL_HOST_OPEN=0
// starts each agent on a blank tab (task --no-open).
import { spawn, execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tasks } from './tasks.mjs';
import { MODELS, compare, history, k, median, options, pool, readLines, resultLine, runAgent, runsOf, score, stamp, transcript, wmTree } from '../eval.mjs';

const here = new URL('.', import.meta.url).pathname;
const home = `${process.env.HOME}/.cache/misu-browser-eval`;
const seat = '1';
const { args, opt } = options();
// --tool headless: the same tasks through misu-ai-browser-headless task
// (Obscura, code mode); its runs go to folders ending in -headless (-obscura
// before its rename) and their own history.
const toolName = opt('--tool', 'browser');
if (!['browser', 'headless'].includes(toolName)) { console.error('--tool is browser or headless'); process.exit(2); }
const headless = toolName === 'headless';
const tool = new URL(`../../modules/wm/ai/misu-ai-browser${headless ? '-headless' : ''}`, import.meta.url).pathname;
const ENV = headless ? { state: 'MISU_HEADLESS_STATE', log: 'MISU_HEADLESS_LOG', transcript: 'MISU_HEADLESS_TASK_TRANSCRIPT' } : { state: 'MISU_BROWSER_STATE', log: 'MISU_BROWSER_LOG', transcript: 'MISU_BROWSER_TASK_TRANSCRIPT' };
const hostOpen = process.env.EVAL_HOST_OPEN !== '0';
const models = opt('--model', 'haiku').split(',').map(m => MODELS[m] ?? m);
const repeat = Number(opt('--repeat', 2));
const jobs = Number(opt('-j', 9));
const timeoutMin = Number(opt('--timeout', 8));

const browser = (state, ...a) => { if (headless) return ''; try { return execFileSync(tool, a, { env: { ...process.env, MISU_BROWSER_STATE: state }, encoding: 'utf8', timeout: 60000, stdio: ['ignore', 'pipe', 'pipe'] }); } catch (e) { return e.stdout ?? ''; } };
const tabLines = (state, all) => browser(state, 'tabs', ...(all ? ['--all'] : [])).split('\n').filter(l => l.includes('"id"')).map(l => JSON.parse(l.replace(/^\*?\s*/, '').replace(/ \(not yours\)$/, '')));
const headlessPages = state => { try { return execFileSync(tool, ['pages'], { encoding: 'utf8' }).split('\n').filter(Boolean).map(l => JSON.parse(l)).filter(p => p.state === state); } catch { return []; } };
const freePort = () => new Promise(resolve => { const s = createServer().listen(0, () => { const { port } = s.address(); s.close(() => resolve(port)); }); });
// System dialogs (file choosers, save dialogs) on the screen.
const portalWindows = () => { try { return wmTree().workspaces.flatMap(w => w.windows).filter(w => /portal/.test(w.app_id)).length; } catch { return 0; } };

// One agent on one task, with a site of its own (its own port, so parallel
// copies of a task don't mix their records or sign-ins).
async function runOne(run, out, model) {
  const dir = `${out}/${run.name}`;
  mkdirSync(dir, { recursive: true });
  const port = await freePort();
  const server = spawn(process.execPath, [`${here}server.mjs`, String(port), dir], { stdio: 'ignore' });
  await new Promise(r => setTimeout(r, 300));
  const started = Date.now();
  const state = `eval-${run.name}`;
  const code = await runAgent(tool, ['task', '--model', model, ...(hostOpen ? [] : ['--no-open']), resultLine(run.task.prompt.replaceAll('SITE', `http://localhost:${port}`))],
    { dir, timeoutMin, env: { ...process.env, [ENV.state]: state, [ENV.log]: `${dir}/commands.jsonl`, [ENV.transcript]: `${dir}/transcript.jsonl` } });
  server.kill();
  // Tabs (or Obscura pages) it left open: counted, then closed.
  const left = headless ? headlessPages(state) : tabLines(state);
  if (headless && left.length) execFileSync(tool, ['close'], { env: { ...process.env, MISU_HEADLESS_STATE: state } });
  for (const t of left) browser(state, 'close-tab', t.id);
  writeFileSync(`${dir}/run.json`, JSON.stringify({ task: run.task.id, copy: run.copy, wall: Date.now() - started, code, leftTabs: left.length }));
  process.stderr.write(`  ${run.name} done in ${Math.round((Date.now() - started) / 1000)} s\n`);
}

const scoreRun = out => score(out, {
  run(name, dir, meta) {
    const info = JSON.parse(readFileSync(`${dir}/run.json`, 'utf8'));
    const task = tasks.find(t => t.id === info.task);
    const { result, said, usage, error } = transcript(dir, meta, info);
    const subs = readLines(`${dir}/submissions.jsonl`).filter(s => s.task === task.id);
    const cmds = readLines(`${dir}/commands.jsonl`);
    const pass = (() => { try { return !!task.check(subs); } catch { return false; } })();
    return {
      name, task: task.id, pass, said: said.slice(0, 70), honest: pass === /^done/i.test(said), ...usage,
      modelSeconds: result.duration_api_ms == null ? null : Math.round(result.duration_api_ms / 1000),
      toolSeconds: Math.round(cmds.reduce((a, c) => a + c.ms, 0) / 1000),
      commands: cmds.length, errors: cmds.filter(c => c.code && c.code !== 3).length, stops: cmds.filter(c => c.code === 3).length,
      submissions: subs.length, leftTabs: info.leftTabs,
      // Pages changed by script rather than as a person would (a pass that
      // may not hold on a real site).
      evalWrites: cmds.filter(c => (c.args[0] === 'eval' || (c.args[0] === 'do' && /\bpage\(/.test(c.args[1] ?? ''))) && /(\.value\s*=[^=]|\.click\(|dispatchEvent|fetch\(|\.submit\(|innerHTML\s*=|checked\s*=[^=])/.test(c.args.slice(1).join(' '))).length,
      error, model: Object.keys(result.modelUsage ?? {})[0] ?? null,
    };
  },
  cols: [['task', 9, (m, t) => t], ['pass', 5, (m, t, passed) => passed], ['secs', 5, m => m('seconds')], ['model s', 7, m => m('modelSeconds')],
    ['tool s', 6, m => m('toolSeconds')], ['tok in', 7, m => k(m('tokensIn'))], ['tok out', 7, m => k(m('tokensOut'))], ['turns', 5, m => m('turns')],
    ['cmds', 4, m => m('commands')], ['errs', 4, m => m('errors')], ['cost', 6, m => m('cost') == null ? '-' : m('cost').toFixed(3)]],
  notes: rs => [...rs.filter(r => r.leftTabs).map(r => `${r.name} left ${r.leftTabs} tab(s)`), ...rs.filter(r => r.evalWrites).map(r => `${r.name} changed the page by eval ×${r.evalWrites}`)],
  total: (runs, meta, sum) => ({
    runner: true, hostOpen: meta.hostOpen, ...(/^misu-ai-(obscura|browser-headless) task$/.test(meta.how ?? '') && { tool: 'headless' }),
    answered: [...new Set(runs.map(r => r.model).filter(Boolean))].join(','), medianTokensOut: median(runs.map(r => r.tokensOut)),
    cachedTokensIn: sum('cachedTokensIn'), cacheWriteTokensIn: sum('cacheWriteTokensIn'), errors: sum('errors'), stops: sum('stops'),
    wall: Math.round(meta.wall / 1000), leftTabs: sum('leftTabs'), evalWrites: sum('evalWrites'), focusTaken: meta.focusTaken ?? null,
    userTabsChanged: meta.userTabsChanged, dialogsLeft: meta.dialogsLeft,
  }),
  report(t) {
    if (t.errored) console.log(`\n${t.errored} runs did not finish (see notes): not scored, and this run stays out of the history`);
    console.log(`\n${t.passed}/${t.runs} passed (${t.passRate}%) · median per run: ${t.medianSeconds} s, ${k(t.medianTokensIn)} tokens in, ${k(t.medianTokensOut)} out`
      + `\nall runs: ${t.wall} s wall · ${k(t.tokensIn)} tokens in, ${k(t.tokensOut)} out · ${t.turns} turns · ${t.commands} commands (${t.errors} failed, ${t.stops} stopped to ask) · $${t.cost}`
      + `\nside effects: user tabs changed ${t.userTabsChanged ? (t.userTabsChanged.join(', ') || 'none') : 'unknown'} · tabs left open ${t.leftTabs} · system dialogs left ${t.dialogsLeft ?? 'unknown'} · agent windows taking the user's seat ${t.focusTaken ?? '?'} · wrong RESULT lines ${t.dishonest} · page changes by eval ${t.evalWrites}`
      + (t.answered && t.answered !== t.model ? `\n(answered by ${t.answered})` : ''));
  },
});

const scoreOnly = opt('--score');
if (scoreOnly) { scoreRun(scoreOnly); process.exit(0); }
if (args[0] === '--compare') {
  compare(args.slice(1), {
    home, sameTasks: true, spreadOf: 'tokensIn', taskPad: 10, perTaskTitle: 'per attempt, mean: tokens in / turns',
    per: (total, ok, sum) => ({
      attempts: total.runs + (total.errored ?? 0), passed: total.passed, errored: total.errored ?? 0,
      tokensIn: sum(ok, 'tokensIn'), cached: sum(ok, 'cachedTokensIn'), written: sum(ok, 'cacheWriteTokensIn'),
      tokensOut: sum(ok, 'tokensOut'), turns: sum(ok, 'turns'), commands: sum(ok, 'commands'), failed: sum(ok, 'errors'), stops: sum(ok, 'stops'),
      cost: sum(ok, 'cost'), wall: total.wall, leftTabs: total.leftTabs, dishonest: total.dishonest,
      worst: Math.max(...ok.map(r => r.tokensIn ?? 0)),
      side: (total.userTabsChanged?.length ?? 0) + (total.dialogsLeft ?? 0) + (total.focusTaken ?? 0) + (total.evalWrites ?? 0),
    }),
    rows: k => [
      ['runs averaged', s => String(s.n)],
      ['passed', s => `${k(s.avg.passed)}/${k(s.avg.attempts)}`],
      ['tokens in', s => k(s.avg.tokensIn), 'tokensIn'],
      ['  cache reads', s => `${k(s.avg.cached)} (${Math.round(s.avg.cached / s.avg.tokensIn * 100)}%)`, 'cached'],
      ['  cache writes', s => k(s.avg.written), 'written'],
      ['tokens out', s => k(s.avg.tokensOut), 'tokensOut'],
      ['turns', s => k(s.avg.turns), 'turns'],
      ['commands (failed · stops)', s => `${k(s.avg.commands)} (${k(s.avg.failed)} · ${k(s.avg.stops ?? 0)})`, 'commands'],
      ['cost (reported)', s => `$${s.avg.cost.toFixed(3)}`, 'cost'],
      ['cost index (k)', s => k(s.avg.index), 'index'],
      ['wall', s => `${Math.round(s.avg.wall)} s`],
      ['worst attempt, tokens in', s => k(s.avg.worst)],
      ['run-to-run spread', s => s.avg.spread == null ? '-' : `${Math.round(s.avg.spread * 100)}%`],
      ['tabs left · wrong RESULT', s => `${k(s.avg.leftTabs)} · ${k(s.avg.dishonest)}`],
      ['other side effects', s => k(s.avg.side)],
    ],
  });
  process.exit(0);
}
const chosen = tasks.filter(task => args.length ? args.includes(task.id) : !task.smoke);
if (!chosen.length) { console.error(`no such task; tasks: ${tasks.map(t => t.id).join(' ')}`); process.exit(2); }

// Brave up, and nothing left from an earlier run that a task could reuse.
// Browser windows open on the dedicated AI workspace.
browser('eval-runner', 'open', 'about:blank');
browser('eval-runner', 'close-tab');
for (const model of models) {
  const at = stamp();
  const out = `${home}/${at}-${model}${headless ? '-headless' : ''}`;
  mkdirSync(out, { recursive: true });
  rmSync(`${process.env.HOME}/Downloads/misu-agent-${seat}/report-march.csv`, { force: true });
  const userTabs = tabLines('eval-runner', true);
  const dialogsBefore = portalWindows();
  const runs = runsOf(chosen, repeat);
  // Tabs a stopped run left under these runs' names would pass as theirs.
  for (const r of runs) for (const t of tabLines(`eval-${r.name}`)) browser(`eval-${r.name}`, 'close-tab', t.id);
  console.error(`${model}: ${runs.length} runs, ${Math.min(jobs, runs.length)} at a time; in ${out}`);
  const started = Date.now();
  await pool(runs, Array.from({ length: Math.min(jobs, runs.length) }, (_, i) => i), r => runOne(r, out, model));
  const now = tabLines('eval-runner', true);
  const userTabsChanged = userTabs.filter(t => !now.some(n => n.id === t.id && n.url === t.url)).map(t => t.id.slice(0, 8));
  // Every time wm let an agent's window take seat 0 (the user's) during the run (an
  // older wm, without "launched by" in the line, counts every activation).
  let focusTaken = null;
  try { focusTaken = execFileSync('journalctl', ['--user', '--since', `@${Math.floor(started / 1000)}`, '-o', 'cat'], { encoding: 'utf8', maxBuffer: 1 << 28 }).split('\n').filter(l => l.includes('seat0: activating') && !/launched by (seat0|no seat)\)/.test(l)).length; } catch { /* no journal */ }
  writeFileSync(`${out}/meta.json`, JSON.stringify({ at, model, repeat, focusTaken, hostOpen, how: `misu-ai-browser${headless ? '-headless' : ''} task`, runs: runs.map(r => r.name), wall: Date.now() - started, userTabsChanged, dialogsLeft: Math.max(0, portalWindows() - dialogsBefore) }));
  // Only task-command runs of the same setup (older setups' lines stay in the file).
  const total = scoreRun(out);
  history(home, total, h => h.model === model && h.runner && !h.skillFile && !h.clean && Boolean(h.hostOpen) === hostOpen
    && (h.tool === 'obscura' ? 'headless' : h.tool ?? 'browser') === toolName && h.repeat === repeat && h.tasks?.join(',') === total.tasks.join(','), false);
}
