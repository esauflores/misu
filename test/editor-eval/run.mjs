#!/usr/bin/env node
// Measures how well agents work in their own Zed with misu-ai-editor task:
// each task in tasks.mjs goes, as a plain request, to that command
// (modules/wm/ai/misu-ai-editor), one per agent seat at a time, working on a fresh copy of the
// fixture projects, with a Zed instance of its own (MISU_AI_EDITOR_DIR).
// Whether a task is done comes from that Zed's state (misu-ai-editor state
// --json) and the files after the run, not from what the agent says; time,
// tokens, turns and cost from the model's own report.
//
//   test/editor-eval/run.mjs [--model M] [--repeat N] [--timeout MIN] [TASK...]
//   test/editor-eval/run.mjs --score DIR      score a finished run again
//   test/editor-eval/run.mjs --compare NAME=RUN[,RUN...] NAME=RUN[,RUN...] [--tasks]
//
// Every model gets the task agent's one prompt and skill: fable, opus, sonnet,
// haiku (default) in Claude, luna (any gpt-*) in Codex, which reports no
// cost, so it comes from its tokens at API prices. Measure as
// test/editor-eval/OPTIMIZATIONS.md sets out. One agent per agent seat at
// a time, all seats at once: each its own seat, workspace and Zed. Runs go to ~/.cache/misu-zed-eval/<time>-<model>/;
// history.jsonl there keeps a line per run.
import { spawn, execFileSync } from 'node:child_process';
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { tasks } from './tasks.mjs';

const MODELS = { fable: 'claude-fable-5-2', opus: 'claude-opus-5-5', sonnet: 'claude-sonnet-5-5', haiku: 'claude-haiku-5-5', luna: 'gpt-6-luna' };
// OpenAI API list prices, $ per million tokens.
const CODEX_PRICES = { 'gpt-6-luna': { input: 0.10, cached: 0.01, output: 0.50 } };
const here = new URL('.', import.meta.url).pathname;
const home = `${process.env.HOME}/.cache/misu-zed-eval`;
const zed = new URL('../../modules/wm/ai/misu-ai-editor', import.meta.url).pathname;
const args = process.argv.slice(2);
const opt = (name, fallback) => { const i = args.indexOf(name); return i < 0 ? fallback : args.splice(i, 2)[1]; };
const scoreOnly = opt('--score');
const requestedModel = opt('--model', 'haiku');
const model = MODELS[requestedModel] ?? requestedModel;
const codex = model.startsWith('gpt-');
const how = 'misu-ai-editor task';
const repeat = Number(opt('--repeat', 2));
const timeoutMin = Number(opt('--timeout', 6));
if (args[0] === '--compare') { compare(args.slice(1)); process.exit(0); }
const chosen = args.length ? tasks.filter(t => args.includes(t.id)) : tasks;
if (!chosen.length) { console.error(`no such task; tasks: ${tasks.map(t => t.id).join(' ')}`); process.exit(2); }

const readLines = f => existsSync(f) ? readFileSync(f, 'utf8').split('\n').filter(Boolean).flatMap(l => { try { return [JSON.parse(l)]; } catch { return []; } }) : [];
const median = xs => { const v = xs.filter(x => x != null).sort((a, b) => a - b); return v.length ? v[Math.floor((v.length - 1) / 2)] : null; };
const sleep = ms => new Promise(r => setTimeout(r, ms));
const zedState = dir => { try { return JSON.parse(execFileSync(zed, ['state', '--json'], { env: { ...process.env, MISU_AI_EDITOR_DIR: dir }, encoding: 'utf8' })); } catch (e) { return { running: null, windows: [], error: String(e.message).slice(0, 200) }; } };
const trusted = (dir, path) => { try { return execFileSync('sqlite3', ['-readonly', `${dir}/db/0-stable/db.sqlite`, `SELECT count(*) FROM trusted_worktrees WHERE '${path}' = absolute_path OR '${path}' LIKE absolute_path || '/%'`], { encoding: 'utf8' }).trim() !== '0'; } catch { return false; } };
const zedWindows = () => { try { return JSON.parse(execFileSync('wm', ['msg', 'tree'], { encoding: 'utf8' })).result.workspaces.flatMap(w => w.windows).filter(w => w.app_id === 'dev.zed.Zed').length; } catch { return 0; } };
const files = d => readdirSync(d, { recursive: true, withFileTypes: true }).filter(f => f.isFile()).map(f => `${f.parentPath}/${f.name}`.slice(d.length + 1));

function prompt(task, run) {
  return `${task.prompt.replaceAll('PROJ', run.proj).replaceAll('OTHER', run.other).replaceAll('UNTRUSTED', run.untrusted)}\n\nEnd with one line: \`RESULT: done\` or \`RESULT: failed: <why>\`.`;
}

async function runOne(run, out, seat) {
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
  const env = { ...process.env, MISU_AI_EDITOR_DIR: zedDir, MISU_AI_SEAT: String(seat) };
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
  const code = setupFailed ? null : await new Promise(resolve => {
    // The task command, from the project's folder, as a caller runs it.
    const child = spawn(zed, ['task', '--model', model, '--timeout', String(timeoutMin), prompt(run.task, run)],
      { cwd: run.proj, env: { ...env, MISU_AI_EDITOR_TASK_TRANSCRIPT: `${dir}/transcript.jsonl` }, stdio: ['ignore', 'pipe', 'pipe'] });
    let stdout = '', stderr = '';
    child.stdout.on('data', d => { stdout += d; });
    child.stderr.on('data', d => { stderr += d; });
    child.on('close', c => {
      writeFileSync(`${dir}/report.txt`, stdout);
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

// A codex exec --json transcript in the shape of Claude's result line (its
// input_tokens include the cached ones), and its shell commands.
function codexResult(lines, model) {
  const turns = lines.filter(l => l.type === 'turn.completed');
  const failed = lines.findLast(l => l.type === 'turn.failed' || l.type === 'error');
  if (!turns.length) return failed ? { type: 'result', is_error: true, result: failed.error?.message ?? failed.message ?? 'error' } : {};
  const add = k => turns.reduce((a, t) => a + (t.usage?.[k] ?? 0), 0);
  const [input, cached, output] = ['input_tokens', 'cached_input_tokens', 'output_tokens'].map(add);
  const p = CODEX_PRICES[model];
  const items = lines.filter(l => l.type === 'item.completed').map(l => l.item);
  const commands = items.filter(i => i.type === 'command_execution');
  return {
    type: 'result', result: items.findLast(i => i.type === 'agent_message')?.text ?? '',
    usage: { input_tokens: input - cached, cache_creation_input_tokens: 0, cache_read_input_tokens: cached, output_tokens: output },
    num_turns: items.filter(i => i.type === 'agent_message' || i.type === 'command_execution').length,
    total_cost_usd: p ? ((input - cached) * p.input + cached * p.cached + output * p.output) / 1e6 : null,
    commands: commands.map(c => c.command ?? ''), failedCommands: commands.filter(c => c.exit_code).length,
  };
}

function score(out) {
  const meta = JSON.parse(readFileSync(`${out}/meta.json`, 'utf8'));
  const original = Object.fromEntries(files(`${here}fixtures/proj`).map(f => [f, readFileSync(`${here}fixtures/proj/${f}`, 'utf8')]));
  let runs = meta.runs.map(name => {
    const dir = `${out}/${name}`;
    const info = JSON.parse(readFileSync(`${dir}/run.json`, 'utf8'));
    const task = tasks.find(t => t.id === info.task);
    const lines = readLines(`${dir}/transcript.jsonl`);
    const result = codexOf(meta) ? codexResult(lines, meta.model) : lines.findLast(l => l.type === 'result') ?? {};
    const state = JSON.parse(readFileSync(`${dir}/state.json`, 'utf8'));
    const now = JSON.parse(readFileSync(`${dir}/files.json`, 'utf8'));
    const fileView = {
      root: info.proj, other: info.other, untrusted: info.untrusted,
      read: f => now[f], original: f => original[f],
      // What Zed's language servers write (a Rust project's build) isn't the agent's.
      changed: () => [...new Set([...Object.keys(now), ...Object.keys(original)])].filter(f => !/^(target\/|Cargo\.lock$)/.test(f) && now[f] !== original[f]),
    };
    const pass = (() => { try { return !!task.check(state, fileView, info); } catch { return false; } })();
    const said = /RESULT:\s*(done|failed.*)/i.exec(result.result ?? '')?.[1] ?? '(no result line)';
    const calls = lines.filter(l => l.type === 'assistant').flatMap(l => l.message?.content ?? []).filter(c => c.type === 'tool_use');
    const bash = result.commands ?? calls.filter(c => c.name === 'Bash').map(c => c.input?.command ?? '');
    const u = result.usage;
    const cost = result.total_cost_usd;
    // The first request's cache writes: the session's own context (Claude
    // Code's prompt, the skills listing, reminders) with the task, which a
    // caller's running session has written already.
    const first = lines.find(l => l.type === 'assistant')?.message?.usage;
    return {
      name, task: task.id, pass, said: said.slice(0, 70), honest: pass === /^done/i.test(said),
      seconds: Math.round(info.wall / 1000),
      tokensIn: u ? (u.input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) : null,
      cachedTokensIn: u?.cache_read_input_tokens ?? null, cacheWriteTokensIn: u?.cache_creation_input_tokens ?? null,
      firstWrite: first?.cache_creation_input_tokens ?? 0,
      skillCalls: calls.filter(c => c.name === 'Skill').length,
      tokensOut: u?.output_tokens ?? null, turns: result.num_turns ?? null, cost: cost ?? null,
      commands: bash.length, failedCommands: result.failedCommands ?? 0, shots: bash.filter(c => /misu-ai-seat shot/.test(c)).length, denied: result.permission_denials?.length ?? 0,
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
    + `\nall runs: ${k(total.tokensIn)} tokens in (${k(total.cached)} cache reads, ${k(total.tokensIn - total.cached)} uncached, ${k(total.written)} writes, ${k(total.firstWrite)} of them in first requests), ${k(total.tokensOut)} out · ${total.turns} turns · ${total.commands} commands (${total.failedCommands} failed) · ${total.shots} screenshots · $${total.cost}${codexOf(meta) ? ' at API prices' : ''}`
    + `\nside effects: commands denied ${total.denied} · Zed windows left ${total.zedWindowsLeft} · wrong RESULT lines ${total.dishonest}`);
  writeFileSync(`${out}/summary.json`, JSON.stringify({ total, runs }, null, 1));
  return total;
}

// --compare: variants side by side, as OPTIMIZATIONS.md sets out. Each is
// one or more finished runs (their folders, or the time they started),
// averaged per run; the first is the control.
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
  // Tokens weighed as the API prices them against input: cache writes 1.25x,
  // reads 0.1x, output 5x.
  const index = (tin, cached, written, out) => ((tin - cached - written) + 1.25 * written + 0.1 * cached + 5 * out) / 1000;
  const stats = groups.map(({ name, dirs }) => {
    const batches = dirs.map(d => JSON.parse(readFileSync(`${d}/summary.json`, 'utf8')));
    for (const b of batches) if (b.runs.some(r => r.cachedTokensIn === undefined)) {
      console.error(`${b.total.dir}: scored before the cache split; run test/editor-eval/run.mjs --score ${b.total.dir} first`); process.exit(2);
    }
    const tasks = batches[0].total.tasks.join(',');
    for (const b of batches) if (b.total.tasks.join(',') !== tasks || b.total.repeat !== batches[0].total.repeat) {
      console.error(`${name}: its runs cover different tasks or repeats`); process.exit(2);
    }
    const per = batches.map(({ total, runs }) => {
      const ok = runs.filter(r => !r.error);
      const p = {
        attempts: total.runs + (total.errored ?? 0), passed: total.passed, errored: total.errored ?? 0,
        tokensIn: sum(ok, 'tokensIn'), cached: sum(ok, 'cachedTokensIn'), written: sum(ok, 'cacheWriteTokensIn'), firstWrite: sum(ok, 'firstWrite'),
        tokensOut: sum(ok, 'tokensOut'), turns: sum(ok, 'turns'), commands: sum(ok, 'commands'), failedCommands: sum(ok, 'failedCommands'), skillCalls: sum(ok, 'skillCalls'),
        denied: sum(ok, 'denied'), shots: sum(ok, 'shots'), cost: sum(ok, 'cost'), wall: total.wall / 1000,
        dishonest: total.dishonest, windowsLeft: total.zedWindowsLeft ?? 0, worst: Math.max(...ok.map(r => r.tokensIn ?? 0)),
      };
      p.index = index(p.tokensIn, p.cached, p.written, p.tokensOut);
      // Without the first request's writes: what the task adds to a session
      // that already has its context cached.
      p.taskIndex = p.index - 1.25 * p.firstWrite / 1000;
      return p;
    });
    const avg = Object.fromEntries(Object.keys(per[0]).map(k => [k, mean(per.map(p => p[k]))]));
    avg.worst = Math.max(...per.map(p => p.worst));
    avg.spread = per.length > 1 ? (Math.max(...per.map(p => p.index)) - Math.min(...per.map(p => p.index))) / avg.index : null;
    const byTask = {};
    for (const { runs } of batches) for (const r of runs.filter(r => !r.error)) (byTask[r.task] ??= []).push(r);
    const harness = ['misu-zed command', 'misu-ai-zed task', 'misu-ai-editor task'].includes(batches[0].total.how) && !batches[0].total.variant ? 'task agent' : 'older harness';
    return { name, n: batches.length, at: batches.map(b => b.total.at), model: batches[0].total.model, tasks, harness, avg, byTask };
  });

  const k = n => n == null ? '-' : Math.abs(n) >= 1e6 ? `${(n / 1e6).toFixed(2)}M` : Math.abs(n) >= 1000 ? `${Math.round(n / 1000)}k` : String(Math.round(n * 10) / 10);
  const pct = (a, b) => b ? `${a >= b ? '+' : '−'}${Math.abs((a - b) / b * 100).toFixed(1)}%` : '';
  const base = stats[0].avg;
  const rows = [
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
  ];
  const w0 = Math.max(...rows.map(r => r[0].length));
  const cell = s => s.padStart(Math.max(20, ...stats.map(x => x.name.length)));
  console.log(`model ${stats[0].model} · per run (one full batch), averaged over each variant's runs`);
  for (const s of stats) console.log(`  ${s.name}: ${s.at.join(', ')}`);
  if (new Set(stats.map(s => s.tasks)).size > 1) console.log('  (variants cover different tasks: not comparable)');
  if (new Set(stats.map(s => s.harness)).size > 1) console.log('  (variants ran in different harnesses: compare the index without first writes)');
  console.log('\n' + ''.padEnd(w0) + stats.map(s => '  ' + cell(s.name)).join(''));
  for (const [label, f, key] of rows) {
    console.log(label.padEnd(w0) + stats.map((s, i) => '  ' + cell(f(s) + (key && i ? ` ${pct(s.avg[key], base[key])}` : ''))).join(''));
  }
  if (perTask) {
    const tasks = Object.keys(stats[0].byTask);
    console.log('\nper attempt, mean: tokens in / turns, passed');
    console.log('task'.padEnd(14) + stats.map(s => '  ' + cell(s.name)).join(''));
    for (const t of tasks) {
      console.log(t.padEnd(14) + stats.map(s => {
        const rs = s.byTask[t] ?? [];
        return '  ' + cell(rs.length ? `${k(mean(rs.map(r => r.tokensIn ?? 0)))} / ${k(mean(rs.map(r => r.turns ?? 0)))} ${rs.filter(r => r.pass).length}/${rs.length}` : '-');
      }).join(''));
    }
  }
}
const codexOf = meta => meta.model.startsWith('gpt-');

if (scoreOnly) { score(scoreOnly); process.exit(0); }

const at = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
const out = `${home}/${at}-${model}`;
mkdirSync(out, { recursive: true });
const runs = chosen.flatMap(task => Array.from({ length: repeat }, (_, i) => ({ task, copy: i + 1, name: `${task.id}-${i + 1}` })));
console.error(`${model}: ${runs.length} runs, one per agent seat at a time; in ${out}`);
const windowsBefore = zedWindows();
const started = Date.now();
// A worker per agent seat, each taking the next run.
const agentSeats = JSON.parse(execFileSync('wm', ['msg', 'tree'], { encoding: 'utf8' })).result.seats.map(s => s.id).filter(id => id >= 1);
const queue = [...runs];
await Promise.all(agentSeats.map(async n => { for (let r; (r = queue.shift());) await runOne(r, out, n); }));
process.stderr.write(`${runs.length} runs on ${agentSeats.length} seats in ${Math.round((Date.now() - started) / 1000)} s\n`);
writeFileSync(`${out}/meta.json`, JSON.stringify({ at, model, repeat, how, runs: runs.map(r => r.name), wall: Date.now() - started, zedWindowsLeft: Math.max(0, zedWindows() - windowsBefore) }));
const total = score(out);
const before = readLines(`${home}/history.jsonl`).filter(h => h.model === model && h.how === how && !h.variant && !h.clean).at(-1);
if (before) console.log(`before (${before.at}): ${before.passed}/${before.runs} passed · median ${before.medianSeconds} s, ${Math.round((before.medianTokensIn ?? 0) / 1000)}k tokens in, ${before.medianTurns} turns · $${before.cost}`);
if (!total.errored) appendFileSync(`${home}/history.jsonl`, JSON.stringify(total) + '\n');
