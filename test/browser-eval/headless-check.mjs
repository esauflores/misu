#!/usr/bin/env node
// misu-ai-browser-headless, no model: each eval task done by a fixed script (as a
// good agent would write it), judged by tasks.mjs's own checks. It shows
// what the tool can do on every fixture before a model is involved.
//   node test/browser-eval/headless-check.mjs [TASK...]
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, existsSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { tasks } from './tasks.mjs';

const here = new URL('.', import.meta.url).pathname;
const tool = new URL('../../modules/wm/ai/misu-ai-browser-headless', import.meta.url).pathname;
const essay = `${here}fixtures/essay.txt`;
const scripts = {
  order: `await form({ 'Customer name': 'Grace Hopper', Phone: '555-0100', Large: true, Bacon: true, 'Extra cheese': false, Onion: true, Crust: 'Thin', 'Delivery time': '18:30', Instructions: 'Ring twice' }, { submit: 'Place order' })`,
  login: `await form({ User: 'agent', Password: 'p@ss w0rd!' }, { submit: 'Sign in' }); await form({ 'Display name': 'Ada Lovelace' }, { submit: 'Save' })`,
  frame: `await form({ Email: 'ada@example.com', 'How often': 'Weekly' }, { submit: 'Subscribe' })`,
  overlay: `await click('No thanks'); await click('Add to cart', { near: 'Blue mug' }); await click('Check out', { dialog: 'accept' })`,
  spa: `await click('Customers'); await click('Lin'); await click('Orders'); const r = (await rows()).sort((a, b) => String(b.Date).localeCompare(String(a.Date)))[0]; await click('Report'); await form({ 'Order number': r.Order ?? Object.values(r)[0] }, { submit: 'Send' })`,
  dialog: `await click('Delete', { near: 'old-notes', dialog: 'accept' })`,
  download: `await click('March report'); const total = (await find(/^total/i))[0].split(',')[1]; await back(); await form({ 'Total for March': total }, { submit: 'Send' })`,
  editor: `await fill('css:textarea', 'print(42)'); await click('Run')`,
  feed: `await scrollUntil('Needle'); await click('Like', { near: 'Needle' })`,
  search: `await fill('Search lamps', 'teal'); await click('Favorite', { near: 'Teal floor lamp' })`,
  upload: `await click('+ Add'); await click('File'); await upload(${JSON.stringify(essay)}, 'Browse'); await click('Turn in')`,
  print: 'two steps',
  board: `await drag('Fix login', 'text:Done'); await drag('Update docs', 'text:Done'); await fill('Priority', 7); await click('Save board')`,
  dropzone: `await upload(${JSON.stringify(essay)}); await click('Send')`,
  wizard: String.raw`await form({ 'Full name': 'Ada Lovelace', Street: "12 St James's Square", City: 'London', Country: 'United Kingdom' }, { submit: 'Next' });
    const opts = (await controls()).filter(c => c.role === 'radio').map(c => ({ ...c, price: Number(/\$([\d.]+)/.exec(c.name)[1]) })).sort((a, b) => a.price - b.price);
    await check(opts[0].n); await click('Next');
    await form({ 'Card number': '4242 4242 4242 4242', 'Expiry (MM/YY)': '12/29', CVC: '123' }, { submit: 'Save card' });
    await click('Next'); await click('Place order', { dialog: 'accept' })`,
  paged: String.raw`const all = [];
    for (const p of (await controls()).filter(c => /^Page \d+$/.test(c.name)).map(c => c.name)) { await click(p); all.push(...await rows()); }
    const ok = all.filter(r => / mug$/i.test(r.Product) && r.Stock === 'In stock' && parseFloat(r.Rating) >= 4).sort((a, b) => parseFloat(a.Price.slice(1)) - parseFloat(b.Price.slice(1)));
    log(ok.slice(0, 3));
    for (const p of (await controls()).filter(c => /^Page \d+$/.test(c.name)).map(c => c.name)) { await click(p); if ((await rows()).some(r => r.Product === ok[0].Product)) break; }
    await click('Buy', { near: ok[0].Product })`,
  signup: `const fields = { Username: 'ada', Password: 'analytical1843', Email: 'ada@example.com', 'I accept the terms': true };
    await form(fields, { submit: 'Create account' });
    if ((await text()).includes('taken')) await form({ ...fields, Username: 'ada_lovelace' }, { submit: 'Create account' })`,
  calendar: String.raw`await fill('Name', 'Grace Hopper'); await select('People', '4'); await select('Time', '19:30'); await click('Date');
    while (!(await text()).includes('January 2027')) await click('Next month');
    const days = (await controls()).filter(c => / January 2027$/.test(c.name) && !/disabled/.test(c.state ?? ''));
    const first = days.find(c => /^Monday/.test(c.name)) ?? days.find(c => Number(/, (\d+) /.exec(c.name)[1]) > 4);
    await click(first.n); await click('Book')`,
};

// The tool's own cases, beyond the eval's tasks: a fixture, its scripts in
// turn, and a check of what the site got (task: whose submissions) and of
// what the tool printed (outs[0] is the open's listing, then each script's).
const check = id => subs => tasks.find(t => t.id === id).check(subs);
const cases = {
  // A redrawn control keeps its number; an old page's number never hits the new page's control.
  stale: { url: '/stale.html', task: 'stale', steps: [String.raw`const c = await controls(); const month = c.find(x => x.name === 'Next month').n, go = c.find(x => x.name === 'Continue').n;
    await click(month); await click(month); await click(go);
    log('old number: ' + await click(go).then(() => 'clicked', e => e.message)); await click('Safe')`],
    check: (subs, outs) => subs.length === 1 && subs[0].data.pick === 'safe' && subs[0].data.months === '2' && /was on an earlier page/.test(outs[1]) },
  // A click answered by an alert stops the script, quoting it.
  alert: { url: '/wizard.html', task: 'wizard', steps: [String.raw`await form({ 'Full name': 'Ada Lovelace', Street: "12 St James's Square", City: 'London', Country: 'United Kingdom' }, { submit: 'Next' });
    await check('Pick up at a locker'); await click('Next');
    await form({ 'Card number': '4242 4242 4242 4242', 'Expiry (MM/YY)': '12/29', CVC: '123' }); await click('Next'); log('went on')`,
    String.raw`await click('Save card'); await click('Next'); await click('Place order', { dialog: 'accept' })`],
    check: (subs, outs) => /error: .*alert, "Save your card first\."/.test(outs[1]) && !/went on/.test(outs[1]) && check('wizard')(subs) },
  // An alert from the page's own timer does not stop the click after it.
  timeralert: { url: '/drafts.html', task: 'dialog', steps: [`await wait(3300); await click('Delete', { near: 'old-notes', dialog: 'accept' }); log('went on')`],
    check: (subs, outs) => /went on/.test(outs[1]) && /alert "Your session was refreshed"/.test(outs[1]) && check('dialog')(subs) },
  // Covered controls named over the listing, and the cover in a click's error.
  covered: { url: '/shop.html', task: 'overlay', steps: [`await click('Add to cart', { near: 'Blue mug' })`, `await click('No thanks'); await click('Add to cart', { near: 'Blue mug' }); await click('Check out')`],
    check: (subs, outs) => /^covered by "Join our club!.*": \[1\]/m.test(outs[0]) && /error: .*covered by "Join our club/.test(outs[1]) && check('overlay')(subs) },
  // Places to drop onto by their words: a board's column, a drop area.
  droptext: { url: '/board.html', task: 'board', steps: [`await drag('Fix login', 'Done'); await drag('Update docs', 'Done'); await fill('Priority', 7); await click('Save board')`], check: subs => check('board')(subs) },
  dropzone_text: { url: '/dropzone.html', task: 'dropzone', steps: [`await upload(${JSON.stringify(essay)}, 'Drop files here'); await click('Send')`], check: subs => check('dropzone')(subs) },
};

const freePort = () => new Promise(r => { const s = createServer().listen(0, () => { const { port } = s.address(); s.close(() => r(port)); }); });
const run = (state, ...a) => new Promise(r => {
  const c = spawn(tool, a, { env: { ...process.env, MISU_HEADLESS_STATE: state } });
  let out = ''; c.stdout.on('data', d => { out += d; }); c.stderr.on('data', d => { out += d; });
  c.on('close', code => r({ code, out }));
});
const chosen = process.argv.slice(2).length ? process.argv.slice(2) : [...Object.keys(scripts).filter(k => scripts[k]), ...Object.keys(cases)];
let passed = 0;
for (const id of chosen) {
  if (cases[id]) {
    const c = cases[id];
    const dir = mkdtempSync(join(tmpdir(), 'ocheck-'));
    const port = await freePort();
    const server = spawn(process.execPath, [`${here}server.mjs`, String(port), dir], { stdio: 'ignore' });
    await new Promise(r => setTimeout(r, 300));
    const state = `check-${id}`, t0 = Date.now();
    const outs = [(await run(state, 'open', `http://localhost:${port}${c.url}`)).out];
    for (const step of c.steps) outs.push((await run(state, 'do', step)).out);
    await run(state, 'close');
    server.kill();
    const subs = existsSync(`${dir}/submissions.jsonl`) ? readFileSync(`${dir}/submissions.jsonl`, 'utf8').split('\n').filter(Boolean).map(l => JSON.parse(l)).filter(s => s.task === c.task) : [];
    const ok = (() => { try { return !!c.check(subs, outs); } catch { return false; } })();
    if (ok) passed++;
    console.log(`${ok ? 'PASS' : 'FAIL'} ${id.padEnd(9)} ${String(Date.now() - t0).padStart(6)} ms (tool case)${ok ? '' : `\n  got: ${JSON.stringify(subs.map(s => s.data))}\n  ${outs.slice(1).map(o => o.split('\n').slice(0, 8).join('\n  ')).join('\n  ---\n  ')}`}`);
    continue;
  }
  const task = tasks.find(t => t.id === id);
  const dir = mkdtempSync(join(tmpdir(), 'ocheck-'));
  const port = await freePort();
  const server = spawn(process.execPath, [`${here}server.mjs`, String(port), dir], { stdio: 'ignore' });
  await new Promise(r => setTimeout(r, 300));
  const url = /SITE(\/[^\s,]*)/.exec(task.prompt)[1].replace(/[.,]$/, '');
  const state = `check-${id}`;
  const t0 = Date.now();
  await run(state, 'open', `http://localhost:${port}${url}`);
  let r = { code: 0, out: '' };
  let script = scripts[id];
  if (id === 'print') {
    r = await run(state, 'do', `await click('Print receipt')`);
    const pdf = /saved as a PDF: (\S+\.pdf)/.exec(r.out)?.[1];
    r = await run(state, 'do', `await upload(${JSON.stringify(pdf)}, 'Proof of purchase'); await click('Submit claim')`);
  } else if (script) r = await run(state, 'do', script);
  await run(state, 'close');
  server.kill();
  const subs = existsSync(`${dir}/submissions.jsonl`) ? readFileSync(`${dir}/submissions.jsonl`, 'utf8').split('\n').filter(Boolean).map(l => JSON.parse(l)).filter(s => s.task === id) : [];
  const ok = (() => { try { return !!task.check(subs); } catch { return false; } })();
  if (ok) passed++;
  console.log(`${ok ? 'PASS' : 'FAIL'} ${id.padEnd(9)} ${String(Date.now() - t0).padStart(6)} ms${ok ? '' : `\n  got: ${JSON.stringify(subs.map(s => s.data))}\n  ${r.out.split('\n').slice(0, 14).join('\n  ')}`}`);
}
console.log(`${passed}/${chosen.length} passed`);
