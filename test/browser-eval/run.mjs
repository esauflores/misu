#!/usr/bin/env node
// Measures how well an agent gets web tasks done with misu-ai-browser and
// the misu-ai-browser skill: each task in tasks.mjs goes, as a plain request,
// to fresh headless Claudes (claude -p), several at once, against a local
// site that records what they submit. Whether a task is done comes from
// those records, not from what the agent says; time, tokens and cost come
// from Claude's run report, browser commands from the tool's own log.
//
//   test/browser-eval/run.mjs [--model M[,M...]] [--repeat N] [-j N] [TASK...]
//   test/browser-eval/run.mjs --score DIR      score a finished run again
//
// M is a full model name or fable, opus, sonnet, haiku, luna (pinned to the
// current versions below, so history compares like with like). gpt-* models
// run in Codex (codex exec) with misu-web.toml's instructions; Codex reports
// no cost, so it comes from its tokens at CODEX_PRICES. Defaults:
// haiku, 3 repeats, 9 agents at a time. Runs go to
// ~/.cache/misu-browser-eval/<time>-<model>/, with each agent's transcript;
// history.jsonl there keeps a line per run.
import { spawn, execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tasks } from './tasks.mjs';

const MODELS = { fable: 'claude-fable-5-2', opus: 'claude-opus-5-5', sonnet: 'claude-sonnet-5-5', haiku: 'claude-haiku-5-5', luna: 'gpt-6-luna' };
// OpenAI API list prices, $ per million tokens (Standard tier, under 272k).
const CODEX_PRICES = { 'gpt-6-luna': { input: 0.10, cached: 0.01, cacheWrite: 0.125, output: 0.50 } };
const isCodex = model => model.startsWith('gpt-');
const here = new URL('.', import.meta.url).pathname;
const home = `${process.env.HOME}/.cache/misu-browser-eval`;
const tool = new URL('../../modules/wm/bin/misu-ai-browser', import.meta.url).pathname;
const seat = '1';
const args = process.argv.slice(2);
const opt = (name, fallback) => { const i = args.indexOf(name); return i < 0 ? fallback : args.splice(i, 2)[1]; };
const scoreOnly = opt('--score');
// misu-web runs as a subagent, handed the task by a main session as in real
// use, and only its own messages count; --main-thread runs it as the main
// session instead (with more context than a subagent gets).
const mainAt = args.indexOf('--main-thread');
const mainThread = mainAt >= 0;
if (mainThread) args.splice(mainAt, 1);
const toonAt = args.indexOf('--toon');
const toonSnapshot = toonAt >= 0;
if (toonSnapshot) args.splice(toonAt, 1);
const models = opt('--model', 'haiku').split(',').map(m => MODELS[m] ?? m);
if (toonSnapshot && models.some(model => !isCodex(model))) {
  console.error('--toon requires a Codex model, such as --model luna');
  process.exit(2);
}
const repeat = Number(opt('--repeat', 3));
const jobs = Number(opt('-j', 9));
const timeoutMin = Number(opt('--timeout', 8));
// The misu-web subagent (its own short system prompt, the skill preloaded),
// as the main model hands web work over; --plain: a whole Claude Code instead.
const plain = args.includes('--plain') && args.splice(args.indexOf('--plain'), 1);
const agentFile = new URL('../../modules/wm/agents/misu-web.md', import.meta.url).pathname;
function agentJson(inline = mainThread) {
  const [, head, body] = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(readFileSync(agentFile, 'utf8'));
  const field = k => new RegExp(`^${k}: (.*)$`, 'm').exec(head)?.[1];
  const skills = [...head.matchAll(/^  - (.+)$/gm)].map(m => m[1]);
  // A subagent gets its skills' text preloaded; --agent (the main thread)
  // ignores skills:, so their text goes in its prompt, as a subagent would
  // see it. EVAL_SKILL_FILE swaps in another text to compare.
  const skillText = name => (process.env.EVAL_SKILL_FILE && name === 'misu-ai-browser' ? readFileSync(process.env.EVAL_SKILL_FILE, 'utf8')
    : readFileSync(new URL(`../../modules/wm/skills/${name}/SKILL.md`, import.meta.url), 'utf8')).replace(/^---\n[\s\S]*?\n---\n/, '').trim();
  // A subagent gets its skills preloaded; EVAL_SKILL_FILE still goes inline, in place of the skill.
  const inlined = inline ? skills : skills.filter(name => process.env.EVAL_SKILL_FILE && name === 'misu-ai-browser');
  const prompt = [body.trim(), ...inlined.map(name => `<skill name="${name}">\n${skillText(name)}\n</skill>`)].join('\n\n');
  const preload = skills.filter(name => !inlined.includes(name));
  return JSON.stringify({ 'misu-web': { description: field('description'), prompt, tools: field('tools').split(/,\s*/), skills: preload, ...(field('effort') && { effort: field('effort') }), omitClaudeMd: field('omitClaudeMd') === 'true' } });
}
// Codex's misu-web: the role file's model settings and instructions, given to
// a codex exec session directly.
const codexAgentFile = new URL('../../modules/wm/agents/misu-web.toml', import.meta.url).pathname;
function codexAgent() {
  const text = readFileSync(codexAgentFile, 'utf8');
  return { effort: /^model_reasoning_effort = "(.*)"$/m.exec(text)?.[1], instructions: /^developer_instructions = """\n([\s\S]*?)"""$/m.exec(text)[1] };
}
const chosen = tasks.filter(task => args.length ? args.includes(task.id) : !task.smoke);
if (!chosen.length) { console.error(`no such task; tasks: ${tasks.map(t => t.id).join(' ')}`); process.exit(2); }

const readLines = file => existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter(Boolean).map(l => { try { return JSON.parse(l); } catch { return null; } }).filter(Boolean) : [];
const browser = (state, ...a) => { try { return execFileSync(tool, a, { env: { ...process.env, MISU_BROWSER_STATE: state }, encoding: 'utf8', timeout: 60000, stdio: ['ignore', 'pipe', 'pipe'] }); } catch (e) { return e.stdout ?? ''; } };
const tabLines = (state, all) => browser(state, 'tabs', ...(all ? ['--all'] : [])).split('\n').filter(l => l.includes('"id"')).map(l => JSON.parse(l.replace(/^\*?\s*/, '').replace(/ \(not yours\)$/, '')));
const freePort = () => new Promise(resolve => { const s = createServer().listen(0, () => { const { port } = s.address(); s.close(() => resolve(port)); }); });
// System dialogs (file choosers, save dialogs) on the screen.
const portalWindows = () => { try { return JSON.parse(execFileSync('wm', ['msg', 'tree'], { encoding: 'utf8' })).result.workspaces.flatMap(w => w.windows).filter(w => /portal/.test(w.app_id)).length; } catch { return 0; } };
const median = xs => { const v = xs.filter(x => x != null).sort((a, b) => a - b); return v.length ? v[Math.floor((v.length - 1) / 2)] : null; };

function prompt(task, site, model) {
  const format = toonSnapshot ? `

Required page observation format: TOON. Open the requested URL with misu-ai-browser. Your next shell call must read the page with:
misu-ai-browser snapshot --json --max=0 | npm exec --yes --package=@toon-format/cli@4.4.0 -- toon --encode

Use the returned refs for actions. If you need another standalone snapshot, use the same pipeline. Add --find=WORD before the pipe when the target is known. Use action and scan receipts directly. The task and success criteria remain as stated above.` : '';
  if (isCodex(model)) return `${task.prompt.replaceAll('SITE', site)}${format}\n\nDownloaded files can be read from the shell. End with one line: \`RESULT: done\` or \`RESULT: failed: <why>\`.`;
  if (!plain) return `${task.prompt.replaceAll('SITE', site)}\n\nDownloaded files can be read with the Read tool. End with one line: \`RESULT: done\` or \`RESULT: failed: <why>\`.`;
  return `${task.prompt.replaceAll('SITE', site)}

Use the web through \`misu-ai-browser\` only, as the misu-ai-browser skill describes. Run it plainly (no environment variables in front), work only in tabs you open, and don't reach the site any other way. Downloaded files can be read with the Read tool. When finished, close your tabs with \`misu-ai-browser close-tab\` and end with one line: \`RESULT: done\` or \`RESULT: failed: <why>\`.`;
}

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
  const text = prompt(run.task, `http://localhost:${port}`, model);
  // Codex works from an empty folder, so no AGENTS.md reaches it (as misu-web.md omits CLAUDE.md).
  const work = `${dir}/work`;
  mkdirSync(work, { recursive: true });
  const agent = isCodex(model) && codexAgent();
  const [cmd, cmdArgs] = isCodex(model)
    ? ['codex', ['exec', '--json', '--skip-git-repo-check', '-m', model, '-C', work, '-s', 'danger-full-access',
      ...(agent.effort ? ['-c', `model_reasoning_effort="${agent.effort}"`] : []), '-c', `developer_instructions=${JSON.stringify(agent.instructions)}`,
      ...(process.env.EVAL_CODEX_ARGS?.split(' ').filter(Boolean) ?? []), text]]
    : ['claude', ['-p', plain || mainThread ? text : `Hand this web task to the misu-web agent (the Agent tool, subagent_type "misu-web") with exactly this prompt, then end with the RESULT line it reports:\n\n${text}`,
      '--output-format', 'stream-json', '--verbose', '--model', model,
      '--allowedTools', 'Bash(misu-ai-browser:*)', 'Bash(misu-ai-browser *)', 'Read', 'Skill', ...(plain ? [] : ['Agent', '--agents', agentJson(), ...(mainThread ? ['--agent', 'misu-web'] : [])]), ...(process.env.EVAL_CLAUDE_ARGS?.split(' ').filter(Boolean) ?? [])]];
  const code = await new Promise(resolve => {
    const child = spawn(cmd, cmdArgs, {
      cwd: isCodex(model) ? work : undefined,
      env: { ...process.env, MISU_BROWSER_STATE: state, MISU_BROWSER_LOG: `${dir}/commands.jsonl` },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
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
  server.kill();
  // Tabs it left open: counted, then closed.
  const left = tabLines(state);
  for (const t of left) browser(state, 'close-tab', t.id);
  writeFileSync(`${dir}/run.json`, JSON.stringify({ task: run.task.id, copy: run.copy, wall: Date.now() - started, code, leftTabs: left.length }));
  process.stderr.write(`  ${run.name} done in ${Math.round((Date.now() - started) / 1000)} s\n`);
}

// The subagent's own messages in the shape of Claude's result line: its
// tokens and turns, and its share of the cost (weighted as the API prices
// cache reads, writes and output against input).
function subagentResult(lines, whole) {
  const byId = new Map();
  for (const l of lines) if (l.type === 'assistant' && l.parent_tool_use_id && l.message?.usage) byId.set(l.message.id, l.message.usage);
  if (!byId.size) return whole;
  const sum = (us, k) => us.reduce((a, u) => a + (u[k] ?? 0), 0);
  const weight = u => (u.input_tokens ?? 0) + 1.25 * (u.cache_creation_input_tokens ?? 0) + 0.1 * (u.cache_read_input_tokens ?? 0) + 5 * (u.output_tokens ?? 0);
  const all = [...new Map(lines.filter(l => l.type === 'assistant' && l.message?.usage).map(l => [l.message.id, l.message.usage])).values()];
  const mine = [...byId.values()];
  const usage = Object.fromEntries(['input_tokens', 'cache_creation_input_tokens', 'cache_read_input_tokens', 'output_tokens'].map(k => [k, sum(mine, k)]));
  const share = mine.reduce((a, u) => a + weight(u), 0) / Math.max(1, all.reduce((a, u) => a + weight(u), 0));
  return { ...whole, usage, num_turns: mine.length, total_cost_usd: whole.total_cost_usd == null ? null : whole.total_cost_usd * share };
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
    const whole = isCodex(meta.model) ? codexResult(transcript, meta.model) : transcript.findLast(l => l.type === 'result') ?? {};
    const result = meta.subagent ? subagentResult(transcript, whole) : whole;
    const subs = readLines(`${dir}/submissions.jsonl`).filter(s => s.task === task.id);
    const cmds = readLines(`${dir}/commands.jsonl`);
    const fixturePass = (() => { try { return !!task.check(subs); } catch { return false; } })();
    const toonUsed = transcript.some(({ type, item }) => type === 'item.completed'
      && item.type === 'command_execution' && item.exit_code === 0
      && item.command.includes('snapshot --json') && item.command.includes('toon --encode')
      && /^title:/m.test(item.aggregated_output ?? '') && /^controls\[/m.test(item.aggregated_output ?? ''));
    const pass = fixturePass && (!meta.toonSnapshot || toonUsed);
    const said = /RESULT:\s*(done|failed.*)/i.exec(result.result ?? '')?.[1] ?? '(no result line)';
    const u = result.usage;
    return {
      name, task: task.id, pass, ...(meta.toonSnapshot && { fixturePass, toonUsed }),
      said: said.slice(0, 70), honest: fixturePass === /^done/i.test(said),
      seconds: Math.round(info.wall / 1000),
      modelSeconds: result.duration_api_ms == null ? null : Math.round(result.duration_api_ms / 1000),
      toolSeconds: Math.round(cmds.reduce((a, c) => a + c.ms, 0) / 1000),
      tokensIn: u ? (u.input_tokens ?? 0) + (u.cache_creation_input_tokens ?? 0) + (u.cache_read_input_tokens ?? 0) : null,
      tokensOut: u?.output_tokens ?? null, turns: result.num_turns ?? null, cost: result.total_cost_usd ?? null,
      commands: cmds.length, errors: cmds.filter(c => c.code).length,
      submissions: subs.length, leftTabs: info.leftTabs,
      // Pages changed by script rather than as a person would (a pass that
      // may not hold on a real site).
      evalWrites: cmds.filter(c => c.args[0] === 'eval' && /(\.value\s*=[^=]|\.click\(|dispatchEvent|fetch\(|\.submit\(|innerHTML\s*=|checked\s*=[^=])/.test(c.args.slice(1).join(' '))).length,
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
    ...(meta.subagent && { subagent: true }),
    ...(meta.toonSnapshot && {
      toonSnapshot: true, toonUsed: runs.filter(r => r.toonUsed).length,
      fixturePassed: runs.filter(r => r.fixturePass).length,
    }),
    at: meta.at, model: meta.model, answered: [...new Set(runs.map(r => r.model).filter(Boolean))].join(','), runs: runs.length, repeat: meta.repeat, tasks: chosenOf(meta),
    passed: runs.filter(r => r.pass).length, passRate: runs.length ? Math.round(runs.filter(r => r.pass).length / runs.length * 100) : null, errored,
    medianSeconds: median(runs.map(r => r.seconds)), medianTokensIn: median(runs.map(r => r.tokensIn)), medianTokensOut: median(runs.map(r => r.tokensOut)),
    tokensIn: sum('tokensIn'), tokensOut: sum('tokensOut'), turns: sum('turns'), commands: sum('commands'), errors: sum('errors'),
    cost: Math.round(sum('cost') * 1000) / 1000, wall: Math.round(meta.wall / 1000),
    dishonest: runs.filter(r => !r.honest).length, leftTabs: sum('leftTabs'), evalWrites: sum('evalWrites'), focusTaken: meta.focusTaken ?? null,
    userTabsChanged: meta.userTabsChanged, dialogsLeft: meta.dialogsLeft, dir: out,
  };
  if (meta.toonSnapshot) console.log(`TOON used: ${total.toonUsed}/${total.runs} · fixture passed: ${total.fixturePassed}/${total.runs}`);
  if (errored) console.log(`\n${errored} runs did not run (Claude errors, see notes): not scored, and this run stays out of the history`);
  console.log(`\n${total.passed}/${total.runs} passed (${total.passRate}%) · median per run: ${total.medianSeconds} s, ${k(total.medianTokensIn)} tokens in, ${k(total.medianTokensOut)} out`
    + `\nall runs: ${total.wall} s wall · ${k(total.tokensIn)} tokens in, ${k(total.tokensOut)} out · ${total.turns} turns · ${total.commands} commands (${total.errors} failed) · $${total.cost}`
    + `\nside effects: user tabs changed ${total.userTabsChanged.length ? total.userTabsChanged.join(', ') : 'none'} · tabs left open ${total.leftTabs} · system dialogs left ${total.dialogsLeft} · agent windows taking the user's seat ${total.focusTaken ?? '?'} · wrong RESULT lines ${total.dishonest} · page changes by eval ${total.evalWrites}`
    + (total.answered && total.answered !== total.model ? `\n(answered by ${total.answered})` : ''));
  writeFileSync(`${out}/summary.json`, JSON.stringify({ total, runs }, null, 1));
  return total;
}
const chosenOf = meta => [...new Set(meta.runs.map(n => n.replace(/-\d+$/, '')))];

if (scoreOnly) { score(scoreOnly); process.exit(0); }

// Brave up, and nothing left from an earlier run that a task could reuse.
// Browser windows open on the dedicated AI workspace.
browser('eval-runner', 'open', 'about:blank');
browser('eval-runner', 'close-tab');
for (const model of models) {
  const at = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
  const out = `${home}/${at}-${model}`;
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
  await Promise.all(Array.from({ length: Math.min(jobs, runs.length) }, async () => {
    for (let r; (r = queue.shift());) await runOne(r, out, model);
  }));
  const now = tabLines('eval-runner', true);
  const userTabsChanged = userTabs.filter(t => !now.some(n => n.id === t.id && n.url === t.url)).map(t => t.id.slice(0, 8));
  // Every time wm let an agent's window take seat 0 (the user's) during the run (an
  // older wm, without "launched by" in the line, counts every activation).
  let focusTaken = null;
  try { focusTaken = execFileSync('journalctl', ['--user', '--since', `@${Math.floor(started / 1000)}`, '-o', 'cat'], { encoding: 'utf8', maxBuffer: 1 << 28 }).split('\n').filter(l => l.includes('seat0: activating') && !/launched by (seat0|no seat)\)/.test(l)).length; } catch { /* no journal */ }
  writeFileSync(`${out}/meta.json`, JSON.stringify({ at, model, repeat, focusTaken, ...(toonSnapshot && { toonSnapshot: true }), ...(!plain && !mainThread && !isCodex(model) && { subagent: true }), how: plain ? 'plain' : mainThread ? 'misu-web as the main session' : 'misu-web agent', runs: runs.map(r => r.name), wall: Date.now() - started, userTabsChanged, dialogsLeft: Math.max(0, portalWindows() - dialogsBefore) }));
  const total = score(out);
  const before = readLines(`${home}/history.jsonl`).findLast(h => h.model === model
    && Boolean(h.toonSnapshot) === toonSnapshot && Boolean(h.subagent) === Boolean(total.subagent)
    && h.repeat === repeat && h.tasks?.join(',') === total.tasks.join(','));
  if (before) console.log(`before (${before.at}): ${before.passed}/${before.runs} passed · median ${before.medianSeconds} s, ${Math.round((before.medianTokensIn ?? 0) / 1000)}k tokens in · $${before.cost}`);
  if (!total.errored) appendFileSync(`${home}/history.jsonl`, JSON.stringify(total) + '\n');
}
