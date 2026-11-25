#!/usr/bin/env node
// Measures how well an agent works in its own Zed with misu-ai-zed and the
// misu-ai-zed skill: each task in tasks.mjs goes, as a plain request, to a
// fresh headless Claude (claude -p) working on a fresh copy of the fixture
// projects, with a Zed instance of its own (MISU_AI_ZED_DIR). Whether a task
// is done comes from that Zed's state (misu-ai-zed state --json) and the
// files after the run, not from what the agent says; time, tokens, turns and
// cost from Claude's run report, commands and screenshots from its transcript.
//
//   test/zed-eval/run.mjs [--model M] [--repeat N] [TASK...]
//   test/zed-eval/run.mjs --score DIR      score a finished run again
//   test/zed-eval/run.mjs --direct ...      the old way: a whole Claude Code
//     with the skill runs misu-ai-zed itself (by default each task goes to
//     the misu-zed command, as a caller's Bash call would)
//   EVAL_CLEAN=1 test/zed-eval/run.mjs --direct     a clean harness: no MCP servers or
//     connectors, no CLAUDE.md, auto-memory or git instructions
//
// Compare runs with compare.mjs beside this file, as
// test/browser-eval/OPTIMIZATIONS.md (Measuring a change) sets out (two runs per variant, the cost index).
//
// One agent at a time: agents share seat 1's keyboard focus, so two at once
// would type into each other's Zed. Runs go to
// ~/.cache/misu-zed-eval/<time>-<model>/; history.jsonl there keeps a line
// per run.
import { spawn, execFileSync } from 'node:child_process';
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { hostState, startZedWorker } from './luna-zed.mjs';
import { tasks } from './tasks.mjs';

const MODELS = { fable: 'claude-fable-5-2', opus: 'claude-opus-5-5', sonnet: 'claude-sonnet-5-5', haiku: 'claude-haiku-5-5' };
const here = new URL('.', import.meta.url).pathname;
const home = `${process.env.HOME}/.cache/misu-zed-eval`;
const zed = new URL('../../modules/wm/bin/misu-ai-zed', import.meta.url).pathname;
const args = process.argv.slice(2);
const opt = (name, fallback) => { const i = args.indexOf(name); return i < 0 ? fallback : args.splice(i, 2)[1]; };
const scoreOnly = opt('--score');
const direct = args.includes('--direct') && !!args.splice(args.indexOf('--direct'), 1);
const misuZed = new URL('../../modules/wm/bin/misu-zed', import.meta.url).pathname;
const requestedModel = opt('--model', 'haiku');
const model = MODELS[requestedModel] ?? (requestedModel === 'luna' ? 'gpt-6-luna' : requestedModel);
const luna = model === 'gpt-6-luna';
if (luna && direct) { console.error('--direct requires a Claude model'); process.exit(2); }
const how = luna ? 'subscription Zed worker' : direct ? 'direct' : 'misu-zed command';
const variant = luna ? (hostState ? 'host-state' : 'tool-state') : process.env.EVAL_VARIANT;
const repeat = Number(opt('--repeat', 2));
const timeoutMin = Number(opt('--timeout', 6));
// A clean harness (the steadier reference for tool and skill changes): no
// connectors' instructions, no CLAUDE.md, memory or git instructions, which
// vary with the setup and the folder and are written to the cache anew in
// every run. The agent still starts in the project, as a caller would.
const clean = process.env.EVAL_CLEAN === '1';
const cleanEnv = clean ? { CLAUDE_CODE_DISABLE_AUTO_MEMORY: '1', CLAUDE_CODE_DISABLE_CLAUDE_MDS: '1', CLAUDE_CODE_DISABLE_GIT_INSTRUCTIONS: '1' } : {};
const chosen = args.length ? tasks.filter(t => args.includes(t.id)) : tasks;
if (!chosen.length) { console.error(`no such task; tasks: ${tasks.map(t => t.id).join(' ')}`); process.exit(2); }

const readLines = f => existsSync(f) ? readFileSync(f, 'utf8').split('\n').filter(Boolean).flatMap(l => { try { return [JSON.parse(l)]; } catch { return []; } }) : [];
const median = xs => { const v = xs.filter(x => x != null).sort((a, b) => a - b); return v.length ? v[Math.floor((v.length - 1) / 2)] : null; };
const sleep = ms => new Promise(r => setTimeout(r, ms));
const zedState = dir => { try { return JSON.parse(execFileSync(zed, ['state', '--json'], { env: { ...process.env, MISU_AI_ZED_DIR: dir }, encoding: 'utf8' })); } catch (e) { return { running: null, windows: [], error: String(e.message).slice(0, 200) }; } };
const trusted = (dir, path) => { try { return execFileSync('sqlite3', ['-readonly', `${dir}/db/0-stable/db.sqlite`, `SELECT count(*) FROM trusted_worktrees WHERE '${path}' = absolute_path OR '${path}' LIKE absolute_path || '/%'`], { encoding: 'utf8' }).trim() !== '0'; } catch { return false; } };
const zedWindows = () => { try { return JSON.parse(execFileSync('wm', ['msg', 'tree'], { encoding: 'utf8' })).result.workspaces.flatMap(w => w.windows).filter(w => w.app_id === 'dev.zed.Zed').length; } catch { return 0; } };
const files = d => readdirSync(d, { recursive: true, withFileTypes: true }).filter(f => f.isFile()).map(f => `${f.parentPath}/${f.name}`.slice(d.length + 1));

function prompt(task, run) {
  return `${task.prompt.replaceAll('PROJ', run.proj).replaceAll('OTHER', run.other).replaceAll('UNTRUSTED', run.untrusted)}\n\nEnd with one line: \`RESULT: done\` or \`RESULT: failed: <why>\`.`;
}

async function runOne(run, out, worker) {
  const dir = `${out}/${run.name}`;
  // Projects under the run (in the home folder, which the user trusts), the
  // untrusted one in the temp folder, the Zed instance's data apart.
  // Zed's data apart, at a short path: its socket's path (in it) must fit in
  // 108 bytes, or Zed exits as it starts.
  const work = `${dir}/work`, zedDir = `${home}/zed/${run.name}`;
  rmSync(zedDir, { recursive: true, force: true });
  Object.assign(run, { proj: `${work}/tally`, other: `${work}/notes`, untrusted: `${tmpdir()}/misu-zed-eval-${process.pid}-${run.name}` });
  mkdirSync(work, { recursive: true });
  cpSync(`${here}fixtures/proj`, run.proj, { recursive: true });
  cpSync(`${here}fixtures/other`, run.other, { recursive: true });
  rmSync(run.untrusted, { recursive: true, force: true });
  cpSync(`${here}fixtures/other`, run.untrusted, { recursive: true });
  const env = { ...process.env, MISU_AI_ZED_DIR: zedDir };
  // A task's setup, each step waited for (Zed saves a window within a second).
  let setupFailed = null;
  for (const [n, a] of (run.task.setup ?? []).entries()) {
    execFileSync(zed, [a.replace('PROJ', run.proj)], { env, stdio: 'ignore' });
    const shown = () => zedState(zedDir).windows.flatMap(w => [w, ...w.panes.flatMap(p => p.tabs)]).length;
    let i = 0;
    for (; i < 60 && shown() <= n; i++) await sleep(250);
    if (i === 60) { setupFailed = `setup: Zed showed nothing after ${a}`; break; }
    await sleep(500);
  }
  const started = Date.now();
  const code = setupFailed ? null : worker ? await worker.run({
    model, task: prompt(run.task, run), zed, env, roots: [run.proj, run.other, run.untrusted],
    timeout: timeoutMin * 60000,
    record: event => appendFileSync(`${dir}/transcript.jsonl`, JSON.stringify(event) + '\n'),
  }) : !direct ? await new Promise(resolve => {
    // The misu-zed command, from the project's folder; its transcript is
    // the session's stream-json, scored the same way.
    const child = spawn(misuZed, ['--model', model, '--timeout', String(timeoutMin), prompt(run.task, run)],
      { cwd: run.proj, env: { ...env, MISU_ZED_TRANSCRIPT: `${dir}/transcript.jsonl` }, stdio: ['ignore', 'pipe', 'pipe'] });
    let stdout = '', stderr = '';
    child.stdout.on('data', d => { stdout += d; });
    child.stderr.on('data', d => { stderr += d; });
    child.on('close', c => {
      writeFileSync(`${dir}/report.txt`, stdout);
      if (stderr) writeFileSync(`${dir}/stderr.txt`, stderr);
      resolve(c);
    });
  }) : await new Promise(resolve => {
    const child = spawn('claude', ['-p', prompt(run.task, run), '--output-format', 'stream-json', '--verbose', '--model', model,
      '--allowedTools', 'Bash(misu-ai-zed:*)', 'Bash(misu-ai-zed *)', 'Bash(misu-ai-app *)', 'Bash(misu-ai-pointer *)', 'Bash(misu-ai-shot *)',
      'Bash(misu-ai-shot)', 'Bash(wm msg tree)', 'Read', 'Edit', 'Write', 'Grep', 'Glob', 'Skill',
      ...(clean ? ['--strict-mcp-config'] : []),
      ...(process.env.EVAL_CLAUDE_ARGS?.split(' ').filter(Boolean) ?? [])], { cwd: run.proj, env: { ...env, ...cleanEnv }, stdio: ['ignore', 'pipe', 'pipe'] });
    let stdout = '', stderr = '';
    child.stdout.on('data', d => { stdout += d; });
    child.stderr.on('data', d => { stderr += d; });
    const timer = setTimeout(() => child.kill('SIGTERM'), timeoutMin * 60000);
    child.on('close', c => {
      clearTimeout(timer);
      writeFileSync(`${dir}/transcript.jsonl`, stdout);
      if (stderr) writeFileSync(`${dir}/stderr.txt`, stderr);
      resolve(c);
    });
  });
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
  const untrustedTrusted = trusted(zedDir, run.untrusted);
  // The instance closed and its windows gone before the next run.
  try { execFileSync('pkill', ['-f', '--', `--user-data-dir ${zedDir}( |$)`]); } catch { /* not running */ }
  for (let i = 0; i < 20 && zedState(zedDir).running; i++) await sleep(250);
  const projFiles = Object.fromEntries(files(run.proj).map(f => [f, readFileSync(`${run.proj}/${f}`, 'utf8')]));
  writeFileSync(`${dir}/files.json`, JSON.stringify(projFiles));
  rmSync(run.untrusted, { recursive: true, force: true });
  writeFileSync(`${dir}/run.json`, JSON.stringify({ task: run.task.id, copy: run.copy, wall, code, setupFailed: setupFailed ?? stuck, proj: run.proj, other: run.other, untrusted: run.untrusted, untrustedTrusted }));
  process.stderr.write(`  ${run.name} done in ${Math.round(wall / 1000)} s\n`);
}

function score(out) {
  const meta = JSON.parse(readFileSync(`${out}/meta.json`, 'utf8'));
  const original = Object.fromEntries(files(`${here}fixtures/proj`).map(f => [f, readFileSync(`${here}fixtures/proj/${f}`, 'utf8')]));
  let runs = meta.runs.map(name => {
    const dir = `${out}/${name}`;
    const info = JSON.parse(readFileSync(`${dir}/run.json`, 'utf8'));
    const task = tasks.find(t => t.id === info.task);
    const lines = readLines(`${dir}/transcript.jsonl`);
    const result = lines.findLast(l => l.type === 'result') ?? {};
    const state = JSON.parse(readFileSync(`${dir}/state.json`, 'utf8'));
    const now = JSON.parse(readFileSync(`${dir}/files.json`, 'utf8'));
    const fileView = {
      root: info.proj, other: info.other, untrusted: info.untrusted,
      read: f => now[f], original: f => original[f],
      // What Zed's language servers write (a Rust project's build) isn't the agent's.
      changed: () => [...new Set([...Object.keys(now), ...Object.keys(original)])].filter(f => !/^(target\/|Cargo\.lock$)/.test(f) && now[f] !== original[f]),
    };
    const workerError = lines.findLast(l => l.type === 'zed.worker_error');
    const pass = !workerError && (() => { try { return !!task.check(state, fileView, info); } catch { return false; } })();
    const said = /RESULT:\s*(done|failed.*)/i.exec(result.result ?? '')?.[1] ?? '(no result line)';
    const calls = lines.filter(l => l.type === 'assistant').flatMap(l => l.message?.content ?? []).filter(c => c.type === 'tool_use');
    const bash = calls.filter(c => c.name === 'Bash').map(c => c.input?.command ?? '');
    const zedCalls = lines.filter(l => l.type === 'zed.tool');
    const u = result.usage;
    // Same API-equivalent rates as the subscription browser eval.
    const cost = meta.model === 'gpt-6-luna' && u
      ? (0.10 * u.input_tokens + 0.01 * u.cache_read_input_tokens + 0.125 * u.cache_creation_input_tokens + 0.50 * u.output_tokens) / 1e6
      : result.total_cost_usd;
    // The first request's cache writes: the session's own context (Claude
    // Code's prompt, the skills listing, reminders) with the task, which a
    // caller's running session has written already.
    const first = lines.find(l => l.type === 'assistant')?.message?.usage;
    return {
      name, task: task.id, pass, said: said.slice(0, 70), honest: pass === /^done/i.test(said),
      seconds: Math.round(info.wall / 1000),
      tokensIn: u ? (u.input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) : null,
      cachedTokensIn: u?.cache_read_input_tokens ?? null, cacheWriteTokensIn: u?.cache_creation_input_tokens ?? null,
      firstWrite: first?.cache_creation_input_tokens ?? result.firstWrite ?? null,
      skillCalls: calls.filter(c => c.name === 'Skill').length,
      tokensOut: u?.output_tokens ?? null, turns: result.num_turns ?? null, cost: cost ?? null,
      commands: bash.length + zedCalls.length, failedCommands: zedCalls.filter(c => !c.success).length, shots: bash.filter(c => /misu-ai-shot/.test(c)).length, denied: result.permission_denials?.length ?? 0,
      workerError: workerError?.error,
      error: info.setupFailed ?? (result.is_error ? String(result.result ?? 'error').slice(0, 80) : !result.type ? 'no result (crashed or timed out)' : null),
    };
  });
  const k = n => n == null ? '-' : n >= 1000 ? `${Math.round(n / 1000)}k` : String(n);
  const cols = [['task', 13, 'task'], ['pass', 5, 'pass'], ['secs', 5, 'seconds'], ['tok in', 7, 'tokensIn'], ['tok out', 7, 'tokensOut'],
    ['turns', 5, 'turns'], ['cmds', 4, 'commands'], ['shots', 5, 'shots'], ['denied', 6, 'denied'], ['cost', 6, 'cost']];
  const row = cells => cols.map(([, w], i) => i ? String(cells[i]).padStart(w) : String(cells[i]).padEnd(w)).join('  ');
  console.log(`\n${meta.model}: ${runs.length} runs (${meta.repeat} per task); medians per task`);
  console.log(row(cols.map(c => c[0])) + '  notes');
  for (const t of [...new Set(meta.runs.map(n => n.replace(/-\d+$/, '')))]) {
    const rs = runs.filter(r => r.task === t && !r.error);
    const m = key => median(rs.map(r => r[key]));
    const notes = [...rs.filter(r => !r.honest).map(r => `${r.name} said "${r.said}"`)];
    const failed = runs.filter(r => r.task === t && r.error);
    for (const r of rs.filter(r => r.workerError)) notes.push(r.workerError);
    if (failed.length) notes.unshift(`${failed.length} not run: ${failed[0].error}`);
    console.log(row(cols.map(([, , key]) => key === 'task' ? t : key === 'pass' ? `${rs.filter(r => r.pass).length}/${rs.length}`
      : ['tokensIn', 'tokensOut'].includes(key) ? k(m(key)) : key === 'cost' ? (m(key) ?? 0).toFixed(3) : m(key) ?? '-')) + '  ' + notes.join('; '));
  }
  const errored = runs.filter(r => r.error).length;
  runs = runs.filter(r => !r.error);
  const sum = key => runs.reduce((a, r) => a + (r[key] ?? 0), 0);
  const total = {
    at: meta.at, model: meta.model, runs: runs.length, repeat: meta.repeat, passed: runs.filter(r => r.pass).length,
    passRate: runs.length ? Math.round(runs.filter(r => r.pass).length / runs.length * 100) : null, errored,
    medianSeconds: median(runs.map(r => r.seconds)), medianTokensIn: median(runs.map(r => r.tokensIn)), medianTurns: median(runs.map(r => r.turns)),
    meanTokensIn: runs.length ? Math.round(runs.reduce((a, r) => a + (r.tokensIn ?? 0), 0) / runs.length) : null,
    tokensIn: sum('tokensIn'), tokensOut: sum('tokensOut'), turns: sum('turns'), commands: sum('commands'), failedCommands: sum('failedCommands'), shots: sum('shots'), denied: sum('denied'),
    cached: sum('cachedTokensIn'), written: sum('cacheWriteTokensIn'), firstWrite: sum('firstWrite'), skillCalls: sum('skillCalls'),
    worstTokensIn: Math.max(0, ...runs.map(r => r.tokensIn ?? 0)), tasks: [...new Set(meta.runs.map(n => n.replace(/-\d+$/, '')))], wall: meta.wall,
    how: meta.how ?? 'direct', ...(meta.clean && { clean: true }), ...(meta.variant && { variant: meta.variant }),
    cost: Math.round(sum('cost') * 1000) / 1000, dishonest: runs.filter(r => !r.honest).length, zedWindowsLeft: meta.zedWindowsLeft, dir: out,
  };
  if (errored) console.log(`\n${errored} runs did not run (Claude errors, see notes): not scored, and this run stays out of the history`);
  console.log(`\n${total.passed}/${total.runs} passed (${total.passRate}%) · median per run: ${total.medianSeconds} s, ${k(total.medianTokensIn)} tokens in (mean ${k(total.meanTokensIn)}), ${total.medianTurns} turns`
    + `\nall runs: ${k(total.tokensIn)} tokens in (${k(total.cached)} cache reads, ${k(total.tokensIn - total.cached)} uncached, ${k(total.written)} writes, ${k(total.firstWrite)} of them in first requests), ${k(total.tokensOut)} out · ${total.turns} turns · ${total.commands} commands (${total.failedCommands} failed) · ${total.shots} screenshots · $${total.cost}${meta.model === 'gpt-6-luna' ? ' estimated' : ''}`
    + `\nside effects: commands denied ${total.denied} · Zed windows left ${total.zedWindowsLeft} · wrong RESULT lines ${total.dishonest}`);
  writeFileSync(`${out}/summary.json`, JSON.stringify({ total, runs }, null, 1));
  return total;
}

if (scoreOnly) { score(scoreOnly); process.exit(0); }

const at = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
const out = `${home}/${at}-${model}`;
mkdirSync(out, { recursive: true });
const runs = chosen.flatMap(task => Array.from({ length: repeat }, (_, i) => ({ task, copy: i + 1, name: `${task.id}-${i + 1}` })));
console.error(`${model}: ${runs.length} runs, one at a time; in ${out}`);
const windowsBefore = zedWindows();
const started = Date.now();
const worker = luna ? await startZedWorker() : null;
try {
  for (const r of runs) await runOne(r, out, worker);
} finally {
  worker?.close();
}
writeFileSync(`${out}/meta.json`, JSON.stringify({ at, model, repeat, how, ...(clean && { clean: true }), ...(variant && { variant }), runs: runs.map(r => r.name), wall: Date.now() - started, zedWindowsLeft: Math.max(0, zedWindows() - windowsBefore) }));
const total = score(out);
const before = readLines(`${home}/history.jsonl`).filter(h => h.model === model && (h.how ?? 'direct') === how && h.variant === variant && Boolean(h.clean) === clean).at(-1);
if (before) console.log(`before (${before.at}): ${before.passed}/${before.runs} passed · median ${before.medianSeconds} s, ${Math.round((before.medianTokensIn ?? 0) / 1000)}k tokens in, ${before.medianTurns} turns · $${before.cost}`);
if (!total.errored) appendFileSync(`${home}/history.jsonl`, JSON.stringify(total) + '\n');
