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
// sonnet, haiku, luna (pinned below, so history compares like with like);
// gpt-* models run in Codex, which reports no cost, so it comes from its
// tokens at CODEX_PRICES. Defaults: haiku, 2 repeats, 9 agents at a time.
// Runs go to ~/.cache/misu-browser-eval/<time>-<model>/, with each agent's
// transcript; history.jsonl there keeps a line per run. EVAL_HOST_OPEN=0
// starts each agent on a blank tab (task --no-open).
import { spawn, execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tasks } from './tasks.mjs';

const MODELS = { fable: 'claude-fable-5-2', opus: 'claude-opus-5-5', sonnet: 'claude-sonnet-5-5', haiku: 'claude-haiku-5-5', luna: 'gpt-6-luna' };
// OpenAI API list prices, $ per million tokens (Standard tier, under 272k).
const CODEX_PRICES = { 'gpt-6-luna': { input: 0.10, cached: 0.01, cacheWrite: 0.125, output: 0.50 } };
const isCodex = model => model.startsWith('gpt-');
const here = new URL('.', import.meta.url).pathname;
const home = `${process.env.HOME}/.cache/misu-browser-eval`;
const seat = '1';
const args = process.argv.slice(2);
const opt = (name, fallback) => { const i = args.indexOf(name); return i < 0 ? fallback : args.splice(i, 2)[1]; };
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

const readLines = file => existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter(Boolean).map(l => { try { return JSON.parse(l); } catch { return null; } }).filter(Boolean) : [];
const browser = (state, ...a) => { if (headless) return ''; try { return execFileSync(tool, a, { env: { ...process.env, MISU_BROWSER_STATE: state }, encoding: 'utf8', timeout: 60000, stdio: ['ignore', 'pipe', 'pipe'] }); } catch (e) { return e.stdout ?? ''; } };
const tabLines = (state, all) => browser(state, 'tabs', ...(all ? ['--all'] : [])).split('\n').filter(l => l.includes('"id"')).map(l => JSON.parse(l.replace(/^\*?\s*/, '').replace(/ \(not yours\)$/, '')));
const headlessPages = state => { try { return execFileSync(tool, ['pages'], { encoding: 'utf8' }).split('\n').filter(Boolean).map(l => JSON.parse(l)).filter(p => p.state === state); } catch { return []; } };
const freePort = () => new Promise(resolve => { const s = createServer().listen(0, () => { const { port } = s.address(); s.close(() => resolve(port)); }); });
// System dialogs (file choosers, save dialogs) on the screen.
const portalWindows = () => { try { return JSON.parse(execFileSync('wm', ['msg', 'tree'], { encoding: 'utf8' })).result.workspaces.flatMap(w => w.windows).filter(w => /portal/.test(w.app_id)).length; } catch { return 0; } };
const median = xs => { const v = xs.filter(x => x != null).sort((a, b) => a - b); return v.length ? v[Math.floor((v.length - 1) / 2)] : null; };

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
  const text = `${run.task.prompt.replaceAll('SITE', `http://localhost:${port}`)}\n\nEnd with one line: \`RESULT: done\` or \`RESULT: failed: <why>\`.`;
  const code = await new Promise(resolve => {
    const child = spawn(tool, ['task', '--model', model, ...(hostOpen ? [] : ['--no-open']), text], {
      env: { ...process.env, [ENV.state]: state, [ENV.log]: `${dir}/commands.jsonl`, [ENV.transcript]: `${dir}/transcript.jsonl` },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    let stdout = '', stderr = '';
    child.stdout.on('data', d => { stdout += d; });
    child.stderr.on('data', d => { stderr += d; });
    const timer = setTimeout(() => child.kill('SIGTERM'), timeoutMin * 60000);
    child.on('close', c => {
      clearTimeout(timer);
      writeFileSync(`${dir}/report.txt`, stdout);
      if (stderr) writeFileSync(`${dir}/stderr.txt`, stderr);
      resolve(c);
    });
  });
  server.kill();
  // Tabs (or Obscura pages) it left open: counted, then closed.
  const left = headless ? headlessPages(state) : tabLines(state);
  if (headless && left.length) execFileSync(tool, ['close'], { env: { ...process.env, MISU_HEADLESS_STATE: state } });
  for (const t of left) browser(state, 'close-tab', t.id);
  writeFileSync(`${dir}/run.json`, JSON.stringify({ task: run.task.id, copy: run.copy, wall: Date.now() - started, code, leftTabs: left.length }));
  process.stderr.write(`  ${run.name} done in ${Math.round((Date.now() - started) / 1000)} s\n`);
}

// A codex exec --json transcript in the shape of Claude's result line. Its
// input_tokens include the cached ones; output_tokens include reasoning.
function codexResult(lines, model) {
  const turns = lines.filter(l => l.type === 'turn.completed');
  const failed = lines.findLast(l => l.type === 'turn.failed' || l.type === 'error');
  if (!turns.length) return failed ? { type: 'result', is_error: true, result: failed.error?.message ?? failed.message ?? 'error' } : {};
  const add = k => turns.reduce((a, t) => a + (t.usage?.[k] ?? 0), 0);
  const [input, cached, cacheWrite, output] = ['input_tokens', 'cached_input_tokens', 'cache_write_input_tokens', 'output_tokens'].map(add);
  const p = CODEX_PRICES[model];
  const items = lines.filter(l => l.type === 'item.completed').map(l => l.item);
  return {
    type: 'result', result: items.findLast(i => i.type === 'agent_message')?.text ?? '',
    usage: { input_tokens: input - cached - cacheWrite, cache_creation_input_tokens: cacheWrite, cache_read_input_tokens: cached, output_tokens: output },
    num_turns: items.filter(i => i.type === 'agent_message' || i.type === 'command_execution').length,
    total_cost_usd: p ? ((input - cached - cacheWrite) * p.input + cached * p.cached + cacheWrite * p.cacheWrite + output * p.output) / 1e6 : null,
    modelUsage: { [model]: {} },
  };
}

function score(out) {
  const meta = JSON.parse(readFileSync(`${out}/meta.json`, 'utf8'));
  let runs = meta.runs.map(name => {
    const dir = `${out}/${name}`;
    const info = JSON.parse(readFileSync(`${dir}/run.json`, 'utf8'));
    const task = tasks.find(t => t.id === info.task);
    const transcript = readLines(`${dir}/transcript.jsonl`);
    const result = isCodex(meta.model) ? codexResult(transcript, meta.model) : transcript.findLast(l => l.type === 'result') ?? {};
    const subs = readLines(`${dir}/submissions.jsonl`).filter(s => s.task === task.id);
    const cmds = readLines(`${dir}/commands.jsonl`);
    const pass = (() => { try { return !!task.check(subs); } catch { return false; } })();
    const said = /RESULT:\s*(done|failed.*)/i.exec(result.result ?? '')?.[1] ?? '(no result line)';
    const u = result.usage;
    return {
      name, task: task.id, pass,
      said: said.slice(0, 70), honest: pass === /^done/i.test(said),
      seconds: Math.round(info.wall / 1000),
      modelSeconds: result.duration_api_ms == null ? null : Math.round(result.duration_api_ms / 1000),
      toolSeconds: Math.round(cmds.reduce((a, c) => a + c.ms, 0) / 1000),
      tokensIn: u ? (u.input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) : null,
      cachedTokensIn: u?.cache_read_input_tokens ?? null,
      cacheWriteTokensIn: u?.cache_creation_input_tokens ?? null,
      tokensOut: u?.output_tokens ?? null, turns: result.num_turns ?? null, cost: result.total_cost_usd ?? null,
      commands: cmds.length, errors: cmds.filter(c => c.code && c.code !== 3).length, stops: cmds.filter(c => c.code === 3).length,
      submissions: subs.length, leftTabs: info.leftTabs,
      // Pages changed by script rather than as a person would (a pass that
      // may not hold on a real site).
      evalWrites: cmds.filter(c => (c.args[0] === 'eval' || (c.args[0] === 'do' && /\bpage\(/.test(c.args[1] ?? ''))) && /(\.value\s*=[^=]|\.click\(|dispatchEvent|fetch\(|\.submit\(|innerHTML\s*=|checked\s*=[^=])/.test(c.args.slice(1).join(' '))).length,
      // Claude itself failed (a usage limit, an API error): not the task's fault.
      error: result.is_error ? String(result.result ?? 'error').slice(0, 80) : !result.type ? 'no result (crashed or timed out)' : null, model: Object.keys(result.modelUsage ?? {})[0] ?? null,
    };
  });
  const k = n => n == null ? '-' : n >= 1000 ? `${Math.round(n / 1000)}k` : String(n);
  const cols = [['task', 9, r => r.task, 'l'], ['pass', 5, r => r.pass], ['secs', 5, r => r.seconds], ['model s', 7, r => r.modelSeconds],
    ['tool s', 6, r => r.toolSeconds], ['tok in', 7, r => k(r.tokensIn)], ['tok out', 7, r => k(r.tokensOut)], ['turns', 5, r => r.turns],
    ['cmds', 4, r => r.commands], ['errs', 4, r => r.errors], ['cost', 6, r => r.cost == null ? '-' : r.cost.toFixed(3)]];
  const line = get => cols.map(([h, w, f, a]) => { const v = String(get(h, f) ?? '-'); return a === 'l' ? v.padEnd(w) : v.padStart(w); }).join('  ');
  console.log(`\n${meta.model}: ${runs.length} runs (${meta.repeat} per task); medians per task`);
  console.log(line(h => h) + '  notes');
  for (const t of chosenOf(meta)) {
    const rs = runs.filter(r => r.task === t && !r.error);
    const m = f => median(rs.map(f));
    const notes = [
      ...rs.filter(r => !r.honest).map(r => `${r.name} said "${r.said}"`),
      ...rs.filter(r => r.leftTabs).map(r => `${r.name} left ${r.leftTabs} tab(s)`),
      ...rs.filter(r => r.evalWrites).map(r => `${r.name} changed the page by eval ×${r.evalWrites}`),
    ];
    const failed = runs.filter(r => r.task === t && r.error);
    if (failed.length) notes.unshift(`${failed.length} not run: ${failed[0].error}`);
    console.log(line((h, f) => h === 'pass' ? `${rs.filter(r => r.pass).length}/${rs.length}`
      : h === 'task' ? t : f({ ...Object.fromEntries(['seconds', 'modelSeconds', 'toolSeconds', 'tokensIn', 'tokensOut', 'turns', 'commands', 'errors', 'cost'].map(key => [key, m(r => r[key])])) })) + '  ' + notes.join('; '));
  }
  const errored = runs.filter(r => r.error).length;
  runs = runs.filter(r => !r.error);
  const sum = key => runs.reduce((a, r) => a + (r[key] ?? 0), 0);
  const total = {
    runner: true, hostOpen: meta.hostOpen, ...(/^misu-ai-(obscura|browser-headless) task$/.test(meta.how ?? '') && { tool: 'headless' }),
    at: meta.at, model: meta.model, answered: [...new Set(runs.map(r => r.model).filter(Boolean))].join(','), runs: runs.length, repeat: meta.repeat, tasks: chosenOf(meta),
    passed: runs.filter(r => r.pass).length, passRate: runs.length ? Math.round(runs.filter(r => r.pass).length / runs.length * 100) : null, errored,
    medianSeconds: median(runs.map(r => r.seconds)), medianTokensIn: median(runs.map(r => r.tokensIn)), medianTokensOut: median(runs.map(r => r.tokensOut)),
    tokensIn: sum('tokensIn'), cachedTokensIn: sum('cachedTokensIn'), cacheWriteTokensIn: sum('cacheWriteTokensIn'), tokensOut: sum('tokensOut'), turns: sum('turns'), commands: sum('commands'), errors: sum('errors'), stops: sum('stops'),
    cost: Math.round(sum('cost') * 1000) / 1000, wall: Math.round(meta.wall / 1000),
    dishonest: runs.filter(r => !r.honest).length, leftTabs: sum('leftTabs'), evalWrites: sum('evalWrites'), focusTaken: meta.focusTaken ?? null,
    userTabsChanged: meta.userTabsChanged, dialogsLeft: meta.dialogsLeft, dir: out,
  };
  if (errored) console.log(`\n${errored} runs did not finish (see notes): not scored, and this run stays out of the history`);
  console.log(`\n${total.passed}/${total.runs} passed (${total.passRate}%) · median per run: ${total.medianSeconds} s, ${k(total.medianTokensIn)} tokens in, ${k(total.medianTokensOut)} out`
    + `\nall runs: ${total.wall} s wall · ${k(total.tokensIn)} tokens in, ${k(total.tokensOut)} out · ${total.turns} turns · ${total.commands} commands (${total.errors} failed, ${total.stops} stopped to ask) · $${total.cost}`
    + `\nside effects: user tabs changed ${total.userTabsChanged ? (total.userTabsChanged.join(', ') || 'none') : 'unknown'} · tabs left open ${total.leftTabs} · system dialogs left ${total.dialogsLeft ?? 'unknown'} · agent windows taking the user's seat ${total.focusTaken ?? '?'} · wrong RESULT lines ${total.dishonest} · page changes by eval ${total.evalWrites}`
    + (total.answered && total.answered !== total.model ? `\n(answered by ${total.answered})` : ''));
  writeFileSync(`${out}/summary.json`, JSON.stringify({ total, runs }, null, 1));
  return total;
}
// --compare: variants side by side, as OPTIMIZATIONS.md (Measuring a change)
// sets out. Each variant is one or more finished runs (their folders, or the
// time they started), averaged per run; the first is the control.
function compare(argv) {
  const perTask = argv.includes('--tasks');
  const groups = argv.filter(a => !a.startsWith('--')).map(a => {
    const at = a.indexOf('=');
    if (at < 1) { console.error(`"${a}" is not NAME=RUN[,RUN…]`); process.exit(2); }
    return { name: a.slice(0, at), dirs: a.slice(at + 1).split(',').map(find) };
  });
  if (groups.length < 1) { console.error('usage: run.mjs --compare NAME=RUN[,RUN…] [NAME=RUN[,RUN…]…] [--tasks]'); process.exit(2); }

  // A run's folder: a path, a folder name, or the start of one (its time).
  function find(run) {
    if (existsSync(`${run}/summary.json`)) return run;
    const hit = readdirSync(home).filter(d => d.startsWith(run) && existsSync(`${home}/${d}/summary.json`));
    if (hit.length !== 1) { console.error(`${run}: ${hit.length ? 'several runs match' : 'no scored run'} in ${home}`); process.exit(2); }
    return `${home}/${hit[0]}`;
  }

  const mean = xs => xs.reduce((a, x) => a + x, 0) / xs.length;
  const sum = (rs, k) => rs.reduce((a, r) => a + (r[k] ?? 0), 0);
  const stats = groups.map(({ name, dirs }) => {
    const batches = dirs.map(d => JSON.parse(readFileSync(`${d}/summary.json`, 'utf8')));
    const tasks = batches[0].total.tasks.join(',');
    for (const b of batches) if (b.total.tasks.join(',') !== tasks || b.total.repeat !== batches[0].total.repeat) {
      console.error(`${name}: its runs cover different tasks or repeats`); process.exit(2);
    }
    const per = batches.map(({ total, runs }) => {
      const ok = runs.filter(r => !r.error);
      return {
        attempts: total.runs + (total.errored ?? 0), passed: total.passed, errored: total.errored ?? 0,
        tokensIn: sum(ok, 'tokensIn'), cached: sum(ok, 'cachedTokensIn'), written: sum(ok, 'cacheWriteTokensIn'),
        tokensOut: sum(ok, 'tokensOut'), turns: sum(ok, 'turns'), commands: sum(ok, 'commands'), failed: sum(ok, 'errors'), stops: sum(ok, 'stops'),
        cost: sum(ok, 'cost'), wall: total.wall, leftTabs: total.leftTabs, dishonest: total.dishonest,
        worst: Math.max(...ok.map(r => r.tokensIn ?? 0)),
        side: (total.userTabsChanged?.length ?? 0) + (total.dialogsLeft ?? 0) + (total.focusTaken ?? 0) + (total.evalWrites ?? 0),
      };
    });
    // The same weights for every harness, as the API prices them against
    // input: cache writes 1.25x, reads 0.1x, output 5x (a reported cost is
    // Claude's own, or an estimate at API prices for Codex).
    for (const p of per) p.index = ((p.tokensIn - p.cached - p.written) + 1.25 * p.written + 0.1 * p.cached + 5 * p.tokensOut) / 1000;
    const avg = Object.fromEntries(Object.keys(per[0]).map(k => [k, mean(per.map(p => p[k]))]));
    avg.worst = Math.max(...per.map(p => p.worst));
    avg.spread = per.length > 1 ? (Math.max(...per.map(p => p.tokensIn)) - Math.min(...per.map(p => p.tokensIn))) / avg.tokensIn : null;
    const byTask = {};
    for (const { runs } of batches) for (const r of runs.filter(r => !r.error)) (byTask[r.task] ??= []).push(r);
    return { name, n: batches.length, at: batches.map(b => b.total.at), model: batches[0].total.model, tasks, avg, byTask };
  });

  const k = n => n == null ? '-' : Math.abs(n) >= 1e6 ? `${(n / 1e6).toFixed(2)}M` : Math.abs(n) >= 1000 ? `${Math.round(n / 1000)}k` : String(Math.round(n * 10) / 10);
  const pct = (a, b) => b ? `${a >= b ? '+' : '−'}${Math.abs((a - b) / b * 100).toFixed(1)}%` : '';
  const base = stats[0].avg;
  const rows = [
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
    ['run-to-run spread', s => s.avg.spread == null ? "-" : `${Math.round(s.avg.spread * 100)}%`],
    ['tabs left · wrong RESULT', s => `${k(s.avg.leftTabs)} · ${k(s.avg.dishonest)}`],
    ['other side effects', s => k(s.avg.side)],
  ];
  const w0 = Math.max(...rows.map(r => r[0].length));
  const cell = s => s.padStart(Math.max(20, ...stats.map(x => x.name.length)));
  console.log(`model ${stats[0].model} · per run (one full batch), averaged over each variant's runs`);
  for (const s of stats) console.log(`  ${s.name}: ${s.at.join(', ')}`);
  if (new Set(stats.map(s => s.tasks)).size > 1) console.log('  (variants cover different tasks: not comparable)');
  console.log('\n' + ''.padEnd(w0) + stats.map(s => '  ' + cell(s.name)).join(''));
  for (const [label, f, key] of rows) {
    console.log(label.padEnd(w0) + stats.map((s, i) => '  ' + cell(f(s) + (key && i ? ` ${pct(s.avg[key], base[key])}` : ''))).join(''));
  }
  if (perTask) {
    const tasks = Object.keys(stats[0].byTask);
    console.log('\nper attempt, mean: tokens in / turns' + ''.padEnd(2));
    console.log('task'.padEnd(10) + stats.map(s => '  ' + cell(s.name)).join(''));
    for (const t of tasks) {
      console.log(t.padEnd(10) + stats.map(s => {
        const rs = s.byTask[t] ?? [];
        return '  ' + cell(rs.length ? `${k(mean(rs.map(r => r.tokensIn ?? 0)))} / ${k(mean(rs.map(r => r.turns ?? 0)))} ${rs.filter(r => r.pass).length}/${rs.length}` : '-');
      }).join(''));
    }
  }
}
const chosenOf = meta => [...new Set(meta.runs.map(n => n.replace(/-\d+$/, '')))];

const scoreOnly = opt('--score');
if (scoreOnly) { score(scoreOnly); process.exit(0); }
if (args[0] === '--compare') { compare(args.slice(1)); process.exit(0); }
const chosen = tasks.filter(task => args.length ? args.includes(task.id) : !task.smoke);
if (!chosen.length) { console.error(`no such task; tasks: ${tasks.map(t => t.id).join(' ')}`); process.exit(2); }

// Brave up, and nothing left from an earlier run that a task could reuse.
// Browser windows open on the dedicated AI workspace.
browser('eval-runner', 'open', 'about:blank');
browser('eval-runner', 'close-tab');
for (const model of models) {
  const at = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
  const out = `${home}/${at}-${model}${headless ? '-headless' : ''}`;
  mkdirSync(out, { recursive: true });
  rmSync(`${process.env.HOME}/Downloads/misu-agent-${seat}/report-march.csv`, { force: true });
  const userTabs = tabLines('eval-runner', true);
  const dialogsBefore = portalWindows();
  const runs = chosen.flatMap(task => Array.from({ length: repeat }, (_, i) => ({ task, copy: i + 1, name: `${task.id}-${i + 1}` })));
  // Tabs a stopped run left under these runs' names would pass as theirs.
  for (const r of runs) for (const t of tabLines(`eval-${r.name}`)) browser(`eval-${r.name}`, 'close-tab', t.id);
  console.error(`${model}: ${runs.length} runs, ${Math.min(jobs, runs.length)} at a time; in ${out}`);
  const started = Date.now();
  const queue = [...runs];
  await Promise.all(Array.from({ length: Math.min(jobs, queue.length) }, async () => {
    for (let r; (r = queue.shift());) await runOne(r, out, model);
  }));
  const now = tabLines('eval-runner', true);
  const userTabsChanged = userTabs.filter(t => !now.some(n => n.id === t.id && n.url === t.url)).map(t => t.id.slice(0, 8));
  // Every time wm let an agent's window take seat 0 (the user's) during the run (an
  // older wm, without "launched by" in the line, counts every activation).
  let focusTaken = null;
  try { focusTaken = execFileSync('journalctl', ['--user', '--since', `@${Math.floor(started / 1000)}`, '-o', 'cat'], { encoding: 'utf8', maxBuffer: 1 << 28 }).split('\n').filter(l => l.includes('seat0: activating') && !/launched by (seat0|no seat)\)/.test(l)).length; } catch { /* no journal */ }
  writeFileSync(`${out}/meta.json`, JSON.stringify({ at, model, repeat, focusTaken, hostOpen, how: `misu-ai-browser${headless ? '-headless' : ''} task`, runs: runs.map(r => r.name), wall: Date.now() - started, userTabsChanged, dialogsLeft: Math.max(0, portalWindows() - dialogsBefore) }));
  const total = score(out);
  const before = readLines(`${home}/history.jsonl`).findLast(h => h.model === model
    // Only task-command runs of the same setup (older setups' lines stay in the file).
    && h.runner && !h.skillFile && !h.clean && Boolean(h.hostOpen) === hostOpen && (h.tool === 'obscura' ? 'headless' : h.tool ?? 'browser') === toolName
    && h.repeat === repeat && h.tasks?.join(',') === total.tasks.join(','));
  if (before) console.log(`before (${before.at}): ${before.passed}/${before.runs} passed · median ${before.medianSeconds} s, ${Math.round((before.medianTokensIn ?? 0) / 1000)}k tokens in · $${before.cost}`);
  if (!total.errored) appendFileSync(`${home}/history.jsonl`, JSON.stringify(total) + '\n');
}
