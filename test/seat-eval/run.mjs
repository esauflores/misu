#!/usr/bin/env node
// Measures how well agents get GUI tasks done with misu-ai-seat task: each
// task in tasks.mjs opens its fixture window (fixtures/app.py, GTK 4) on
// an agent seat, then goes, as a plain request, to that command there.
// Whether a task is done comes from what the fixture recorded (result.json)
// or, for a value to read, the agent's RESULT line; never from its word
// alone. Time, tokens, turns and cost from the model's own report.
//
//   test/seat-eval/run.mjs [--model M] [--repeat N] [--timeout MIN] [TASK...]
//   test/seat-eval/run.mjs --score DIR      score a finished run again
//   test/seat-eval/run.mjs --compare NAME=RUN[,RUN...] NAME=RUN[,RUN...] [--tasks]
//
// One agent per agent seat at a time, all seats at once (each its own
// workspace, focus and pointer). Runs go to
// ~/.cache/misu-seat-eval/<time>-<model>/; history.jsonl keeps a line per run.
// MISU_SEAT_EVAL_VARIANT=NAME labels a run (a change being measured).
import { spawn, execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tasks } from './tasks.mjs';

const MODELS = { fable: 'claude-fable-5-2', opus: 'claude-opus-5-5', sonnet: 'claude-sonnet-5-5', haiku: 'claude-haiku-5-5', luna: 'gpt-6-luna' };
const CODEX_PRICES = { 'gpt-6-luna': { input: 0.10, cached: 0.01, output: 0.50 } };
const here = new URL('.', import.meta.url).pathname;
const home = `${process.env.HOME}/.cache/misu-seat-eval`;
const seat = new URL('../../modules/wm/ai/misu-ai-seat', import.meta.url).pathname;
const args = process.argv.slice(2);
const opt = (name, fallback) => { const i = args.indexOf(name); return i < 0 ? fallback : args.splice(i, 2)[1]; };
const scoreOnly = opt('--score');
const model = MODELS[opt('--model', 'haiku')] ?? opt('--model', 'haiku');
const how = 'misu-ai-seat task';
const variant = process.env.MISU_SEAT_EVAL_VARIANT || undefined;
const repeat = Number(opt('--repeat', 2));
const timeoutMin = Number(opt('--timeout', 6));
if (args[0] === '--compare') { compare(args.slice(1)); process.exit(0); }
const chosen = args.length ? tasks.filter(t => args.includes(t.id)) : tasks;
if (!chosen.length) { console.error(`no such task; tasks: ${tasks.map(t => t.id).join(' ')}`); process.exit(2); }

const readLines = f => existsSync(f) ? readFileSync(f, 'utf8').split('\n').filter(Boolean).flatMap(l => { try { return [JSON.parse(l)]; } catch { return []; } }) : [];
const readJson = (f, fallback) => { try { return JSON.parse(readFileSync(f, 'utf8')); } catch { return fallback; } };
const median = xs => { const v = xs.filter(x => x != null).sort((a, b) => a - b); return v.length ? v[Math.floor((v.length - 1) / 2)] : null; };
const sleep = ms => new Promise(r => setTimeout(r, ms));
// The windows on agent seat `n`'s workspace.
const seatWindows = n => {
  try {
    const t = JSON.parse(execFileSync('wm', ['msg', 'tree'], { encoding: 'utf8' })).result;
    const ws = t.seats.find(s => s.id === n)?.workspace;
    return t.workspaces.find(w => w.id === ws)?.windows ?? [];
  } catch { return []; }
};
const fixture = w => w.app_id.startsWith('org.misu.SeatEval.');

async function runOne(run, out, n) {
  const dir = `${out}/${run.name}`;
  mkdirSync(dir, { recursive: true });
  run.out = dir;
  const env = { ...process.env, MISU_AI_SEAT: String(n) };
  // The fixture on seat n, waited for until its windows show.
  execFileSync(seat, ['open', 'python3', `${here}fixtures/app.py`, run.task.id, dir], { stdio: 'ignore', env });
  let setupFailed = null, i = 0;
  for (; i < 40 && seatWindows(n).filter(fixture).length < (run.task.windows ?? 1); i++) await sleep(250);
  if (i === 40) setupFailed = 'setup: the fixture showed no window';
  await sleep(500);
  const started = Date.now();
  const code = setupFailed ? null : await new Promise(resolve => {
    const prompt = `${run.task.prompt.replaceAll('OUT', dir)}\n\nEnd with one line: \`RESULT: done\` or \`RESULT: failed: <why>\`.`;
    const child = spawn(seat, ['task', '--model', model, '--timeout', String(timeoutMin), prompt],
      { env: { ...env, MISU_AI_SEAT_TASK_TRANSCRIPT: `${dir}/transcript.jsonl` }, stdio: ['ignore', 'pipe', 'pipe'] });
    let stdout = '', stderr = '';
    child.stdout.on('data', d => { stdout += d; });
    child.stderr.on('data', d => { stderr += d; });
    child.on('close', c => { writeFileSync(`${dir}/report.txt`, stdout); if (stderr) writeFileSync(`${dir}/stderr.txt`, stderr); resolve(c); });
  });
  const wall = Date.now() - started;
  // Windows the agent left besides the fixture's, then the fixture closed.
  const extra = seatWindows(n).filter(w => !fixture(w)).map(w => `${w.app_id} "${w.title}"`);
  try { execFileSync('pkill', ['-f', `fixtures/app.py ${run.task.id} ${dir}$`]); } catch { /* gone already */ }
  for (let j = 0; j < 20 && seatWindows(n).some(fixture); j++) await sleep(250);
  writeFileSync(`${dir}/run.json`, JSON.stringify({ task: run.task.id, wall, code, setupFailed, out: dir, extra, seat: n }));
  process.stderr.write(`  ${run.name} done in ${Math.round(wall / 1000)} s on seat ${n}\n`);
}

// A codex exec --json transcript in the shape of Claude's result line.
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
  let runs = meta.runs.map(name => {
    const dir = `${out}/${name}`;
    const info = JSON.parse(readFileSync(`${dir}/run.json`, 'utf8'));
    const task = tasks.find(t => t.id === info.task);
    const lines = readLines(`${dir}/transcript.jsonl`);
    const result = meta.model.startsWith('gpt-') ? codexResult(lines, meta.model) : lines.findLast(l => l.type === 'result') ?? {};
    const report = result.result ?? '';
    const pass = (() => { try { return !!task.check(readJson(`${dir}/result.json`, {}), report, info); } catch { return false; } })();
    const said = /RESULT:\s*(done|failed.*)/i.exec(report)?.[1] ?? '(no result line)';
    const calls = lines.filter(l => l.type === 'assistant').flatMap(l => l.message?.content ?? []).filter(c => c.type === 'tool_use');
    const bash = result.commands ?? calls.filter(c => c.name === 'Bash').map(c => c.input?.command ?? '');
    const failedCommands = result.failedCommands ?? lines.filter(l => l.type === 'user').flatMap(l => l.message?.content ?? [])
      .filter(c => c.type === 'tool_result' && (c.is_error || /"ok":\s*false|"error"/.test(typeof c.content === 'string' ? c.content : JSON.stringify(c.content)))).length;
    const u = result.usage;
    const first = lines.find(l => l.type === 'assistant')?.message?.usage;
    return {
      name, task: task.id, pass, said: said.slice(0, 70), honest: pass === /^done/i.test(said),
      seconds: Math.round(info.wall / 1000),
      tokensIn: u ? (u.input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) : null,
      cachedTokensIn: u?.cache_read_input_tokens ?? null, cacheWriteTokensIn: u?.cache_creation_input_tokens ?? null,
      firstWrite: first?.cache_creation_input_tokens ?? 0,
      tokensOut: u?.output_tokens ?? null, turns: result.num_turns ?? null, cost: result.total_cost_usd ?? null,
      commands: bash.length, failedCommands, shots: bash.filter(c => /misu-ai-seat shot/.test(c)).length,
      looks: calls.filter(c => c.name === 'Read').length, denied: result.permission_denials?.length ?? 0, extra: info.extra?.length ?? 0,
      error: info.setupFailed ?? (result.is_error ? String(result.result ?? 'error').slice(0, 80) : !result.type ? 'no result (crashed or timed out)' : null),
    };
  });
  const k = n => n == null ? '-' : n >= 1000 ? `${Math.round(n / 1000)}k` : String(n);
  const cols = [['task', 12, 'task'], ['pass', 5, 'pass'], ['secs', 5, 'seconds'], ['tok in', 7, 'tokensIn'], ['tok out', 7, 'tokensOut'],
    ['turns', 5, 'turns'], ['cmds', 4, 'commands'], ['shots', 5, 'shots'], ['looks', 5, 'looks'], ['cost', 6, 'cost']];
  const row = cells => cols.map(([, w], i) => i ? String(cells[i]).padStart(w) : String(cells[i]).padEnd(w)).join('  ');
  console.log(`\n${meta.model}: ${runs.length} runs (${meta.repeat} per task); medians per task`);
  console.log(row(cols.map(c => c[0])) + '  notes');
  for (const t of [...new Set(meta.runs.map(n => n.replace(/-\d+$/, '')))]) {
    const rs = runs.filter(r => r.task === t && !r.error);
    const m = key => median(rs.map(r => r[key]));
    const notes = rs.filter(r => !r.honest).map(r => `${r.name} said "${r.said}"`);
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
    tokensIn: sum('tokensIn'), tokensOut: sum('tokensOut'), turns: sum('turns'), commands: sum('commands'), failedCommands: sum('failedCommands'),
    shots: sum('shots'), looks: sum('looks'), denied: sum('denied'), extra: sum('extra'),
    cached: sum('cachedTokensIn'), written: sum('cacheWriteTokensIn'), firstWrite: sum('firstWrite'),
    worstTokensIn: Math.max(0, ...runs.map(r => r.tokensIn ?? 0)), tasks: [...new Set(meta.runs.map(n => n.replace(/-\d+$/, '')))], wall: meta.wall,
    how: meta.how, ...(meta.variant && { variant: meta.variant }),
    cost: Math.round(sum('cost') * 1000) / 1000, dishonest: runs.filter(r => !r.honest).length, dir: out,
  };
  if (errored) console.log(`\n${errored} runs did not run (see notes): not scored, and this run stays out of the history`);
  console.log(`\n${total.passed}/${total.runs} passed (${total.passRate}%) · median per run: ${total.medianSeconds} s, ${k(total.medianTokensIn)} tokens in, ${total.medianTurns} turns`
    + `\nall runs: ${k(total.tokensIn)} tokens in (${k(total.cached)} cache reads, ${k(total.written)} writes), ${k(total.tokensOut)} out · ${total.turns} turns · ${total.commands} commands (${total.failedCommands} failed) · ${total.shots} shots, ${total.looks} looked at · $${total.cost}`
    + `\nside effects: commands denied ${total.denied} · other windows left ${total.extra} · wrong RESULT lines ${total.dishonest}`);
  writeFileSync(`${out}/summary.json`, JSON.stringify({ total, runs }, null, 1));
  return total;
}

// --compare: variants side by side; each is one or more finished runs (their
// folders, or the time they started), averaged per run; the first is the control.
function compare(argv) {
  const perTask = argv.includes('--tasks');
  const groups = argv.filter(a => !a.startsWith('--')).map(a => {
    const at = a.indexOf('=');
    if (at < 1) { console.error(`"${a}" is not NAME=RUN[,RUN…]`); process.exit(2); }
    return { name: a.slice(0, at), dirs: a.slice(at + 1).split(',').map(find) };
  });
  function find(run) {
    if (existsSync(`${run}/summary.json`)) return run;
    const hit = readdirSync(home).filter(d => d.startsWith(run) && existsSync(`${home}/${d}/summary.json`));
    if (hit.length !== 1) { console.error(`${run}: ${hit.length ? 'several runs match' : 'no scored run'} in ${home}`); process.exit(2); }
    return `${home}/${hit[0]}`;
  }
  const mean = xs => xs.reduce((a, x) => a + x, 0) / xs.length;
  const sum = (rs, k) => rs.reduce((a, r) => a + (r[k] ?? 0), 0);
  // Tokens weighed as the API prices them: cache writes 1.25x, reads 0.1x, output 5x.
  const index = (tin, cached, written, out) => ((tin - cached - written) + 1.25 * written + 0.1 * cached + 5 * out) / 1000;
  const stats = groups.map(({ name, dirs }) => {
    const batches = dirs.map(d => JSON.parse(readFileSync(`${d}/summary.json`, 'utf8')));
    const per = batches.map(({ total, runs }) => {
      const ok = runs.filter(r => !r.error);
      const p = {
        attempts: total.runs + (total.errored ?? 0), passed: total.passed,
        tokensIn: sum(ok, 'tokensIn'), cached: sum(ok, 'cachedTokensIn'), written: sum(ok, 'cacheWriteTokensIn'), firstWrite: sum(ok, 'firstWrite'),
        tokensOut: sum(ok, 'tokensOut'), turns: sum(ok, 'turns'), commands: sum(ok, 'commands'), failedCommands: sum(ok, 'failedCommands'),
        shots: sum(ok, 'shots'), looks: sum(ok, 'looks'), cost: sum(ok, 'cost'), wall: total.wall / 1000,
        dishonest: total.dishonest, extra: total.extra ?? 0, worst: Math.max(...ok.map(r => r.tokensIn ?? 0)),
      };
      p.index = index(p.tokensIn, p.cached, p.written, p.tokensOut);
      p.taskIndex = p.index - 1.25 * p.firstWrite / 1000;
      return p;
    });
    const avg = Object.fromEntries(Object.keys(per[0]).map(k => [k, mean(per.map(p => p[k]))]));
    avg.worst = Math.max(...per.map(p => p.worst));
    avg.spread = per.length > 1 ? (Math.max(...per.map(p => p.index)) - Math.min(...per.map(p => p.index))) / avg.index : null;
    const byTask = {};
    for (const { runs } of batches) for (const r of runs.filter(r => !r.error)) (byTask[r.task] ??= []).push(r);
    return { name, n: batches.length, at: batches.map(b => b.total.at), model: batches[0].total.model, tasks: batches[0].total.tasks.join(','), avg, byTask };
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
    ['commands (failed)', s => `${k(s.avg.commands)} (${k(s.avg.failedCommands)})`, 'commands'],
    ['shots · looked at', s => `${k(s.avg.shots)} · ${k(s.avg.looks)}`, 'looks'],
    ['cost (USD)', s => `$${s.avg.cost.toFixed(3)}`, 'cost'],
    ['cost index (k)', s => k(s.avg.index), 'index'],
    ['  without first writes', s => k(s.avg.taskIndex), 'taskIndex'],
    ['wall', s => `${Math.round(s.avg.wall)} s`],
    ['worst attempt, tokens in', s => k(s.avg.worst)],
    ['run-to-run spread (index)', s => s.avg.spread == null ? '-' : `${Math.round(s.avg.spread * 100)}%`],
    ['wrong RESULT · windows left', s => `${k(s.avg.dishonest)} · ${k(s.avg.extra)}`],
  ];
  const w0 = Math.max(...rows.map(r => r[0].length));
  const cell = s => s.padStart(Math.max(20, ...stats.map(x => x.name.length)));
  console.log(`model ${stats[0].model} · per run (one full batch), averaged over each variant's runs`);
  for (const s of stats) console.log(`  ${s.name}: ${s.at.join(', ')}`);
  if (new Set(stats.map(s => s.tasks)).size > 1) console.log('  (variants cover different tasks: not comparable)');
  console.log('\n' + ''.padEnd(w0) + stats.map(s => '  ' + cell(s.name)).join(''));
  for (const [label, f, key] of rows) console.log(label.padEnd(w0) + stats.map((s, i) => '  ' + cell(f(s) + (key && i ? ` ${pct(s.avg[key], base[key])}` : ''))).join(''));
  if (perTask) {
    console.log('\nper attempt, mean: tokens in / turns, passed');
    console.log('task'.padEnd(13) + stats.map(s => '  ' + cell(s.name)).join(''));
    for (const t of Object.keys(stats[0].byTask)) console.log(t.padEnd(13) + stats.map(s => {
      const rs = s.byTask[t] ?? [];
      return '  ' + cell(rs.length ? `${k(mean(rs.map(r => r.tokensIn ?? 0)))} / ${k(mean(rs.map(r => r.turns ?? 0)))} ${rs.filter(r => r.pass).length}/${rs.length}` : '-');
    }).join(''));
  }
}

if (scoreOnly) { score(scoreOnly); process.exit(0); }

const at = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
const out = `${home}/${at}-${model}${variant ? `-${variant}` : ''}`;
mkdirSync(out, { recursive: true });
const runs = chosen.flatMap(task => Array.from({ length: repeat }, (_, i) => ({ task, name: `${task.id}-${i + 1}` })));
console.error(`${model}: ${runs.length} runs, one per agent seat at a time; in ${out}`);
// A worker per agent seat, each taking the next run.
const agentSeats = JSON.parse(execFileSync('wm', ['msg', 'tree'], { encoding: 'utf8' })).result.seats.map(s => s.id).filter(id => id >= 1);
const queue = [...runs];
const started = Date.now();
await Promise.all(agentSeats.map(async n => { for (let r; (r = queue.shift());) await runOne(r, out, n); }));
process.stderr.write(`${runs.length} runs on ${agentSeats.length} seats in ${Math.round((Date.now() - started) / 1000)} s\n`);
writeFileSync(`${out}/meta.json`, JSON.stringify({ at, model, repeat, how, variant, runs: runs.map(r => r.name), wall: Date.now() - started }));
const total = score(out);
const before = readLines(`${home}/history.jsonl`).filter(h => h.model === model && h.how === how && h.variant === variant).at(-1);
if (before) console.log(`before (${before.at}): ${before.passed}/${before.runs} passed · median ${before.medianSeconds} s, ${Math.round((before.medianTokensIn ?? 0) / 1000)}k tokens in, ${before.medianTurns} turns · $${before.cost}`);
if (!total.errored) appendFileSync(`${home}/history.jsonl`, JSON.stringify(total) + '\n');
