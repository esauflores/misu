#!/usr/bin/env node
// Compares variants of the Zed eval the way test/browser-eval/OPTIMIZATIONS.md (Measuring a change)
// sets out: each variant is one or more finished runs (their folders under
// ~/.cache/misu-zed-eval, or the time they started), averaged per run; the
// first variant is the control the others are measured against.
//
//   test/zed-eval/compare.mjs NAME=RUN[,RUN…] NAME=RUN[,RUN…] [--tasks]
//
// --tasks adds each task's mean tokens in and turns per attempt. Runs scored
// before the cache split was recorded are scored again first (run.mjs --score).
import { existsSync, readdirSync, readFileSync } from 'node:fs';

const home = `${process.env.HOME}/.cache/misu-zed-eval`;
const args = process.argv.slice(2);
const perTask = args.includes('--tasks');
const groups = args.filter(a => !a.startsWith('--')).map(a => {
  const at = a.indexOf('=');
  if (at < 1) { console.error(`"${a}" is not NAME=RUN[,RUN…]`); process.exit(2); }
  return { name: a.slice(0, at), dirs: a.slice(at + 1).split(',').map(find) };
});
if (groups.length < 1) { console.error('usage: compare.mjs NAME=RUN[,RUN…] [NAME=RUN[,RUN…]…] [--tasks]'); process.exit(2); }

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
    console.error(`${b.total.dir}: scored before the cache split; run test/zed-eval/run.mjs --score ${b.total.dir} first`); process.exit(2);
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
  const harness = batches[0].total.how === 'subscription Zed worker' ? 'Luna worker' : batches[0].total.how === 'misu-zed command' ? 'misu-zed' : batches[0].total.clean ? 'clean' : 'default';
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
