#!/usr/bin/env node
// The browser eval's site: serves fixtures/ and records what each task
// submits (POST /submit/TASK) to OUT/submissions.jsonl, which ../eval.mts
// checks. Pages loaded from localhost embed frames from 127.0.0.1, another
// site, so cross-site frames are part of the test.
//   node server.mts PORT OUT_DIR
import { createServer } from 'node:http';
import { appendFileSync, readFileSync, existsSync, statSync } from 'node:fs';
import { extname, join, normalize } from 'node:path';
import type { IncomingMessage, ServerResponse } from 'node:http';

const [port = '8790', out = '.'] = process.argv.slice(2);
// A sign-in from an earlier run (Brave keeps cookies) doesn't count, nor
// one from a run beside this one (cookies don't tell ports apart: the name does).
const token = Math.random().toString(36).slice(2);
let display = 'agent';
const root = new URL('fixtures/', import.meta.url).pathname;
const types: Record<string, string> = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.csv': 'text/csv', '.json': 'application/json' };

const body = (req: IncomingMessage): Promise<Record<string, any>> => new Promise(resolve => {
  let data = '';
  req.on('data', (c: Buffer) => { data += c; });
  req.on('end', () => {
    if ((req.headers['content-type'] ?? '').includes('json')) { try { return resolve(JSON.parse(data)); } catch { return resolve({ raw: data }); } }
    const form: Record<string, any> = {};
    for (const [k, v] of new URLSearchParams(data)) form[k] = k in form ? ([] as string[]).concat(form[k], v) : v;
    resolve(form);
  });
});

// The first page served clears what the browser kept for this origin: the
// agents' Brave profile is shared, and a port used by an earlier run would
// otherwise bring back its localStorage (a draft already deleted).
let fresh = true;
createServer(async (req: IncomingMessage, res: ServerResponse) => {
  const url = new URL(req.url!.replace(/^\/+/, '/'), `http://${req.headers.host}`);
  const send = (code: number, text: string | Buffer, type = 'text/html; charset=utf-8', headers: Record<string, string> = {}): void => {
    if (fresh && type.startsWith('text/html')) { fresh = false; headers = { 'clear-site-data': '"storage"', ...headers }; }
    res.writeHead(code, { 'content-type': type, ...headers }); res.end(text);
  };
  // A task's result: recorded, then a plain thank-you page.
  const submit = /^\/submit\/([a-z0-9-]+)$/.exec(url.pathname);
  if (submit && req.method === 'POST') {
    const data = await body(req);
    // The account form saves only for a signed-in session.
    if (submit[1] === 'login' && !(req.headers.cookie ?? '').includes(`session${port}=${token}`)) return send(403, '<!doctype html><title>Sign in</title><p>Sign in first.</p>');
    if (submit[1] === 'login' && typeof data.display === 'string') display = data.display;
    appendFileSync(join(out, 'submissions.jsonl'), JSON.stringify({ task: submit[1], at: new Date().toISOString(), data }) + '\n');
    // As real sites do, the confirmation shows what was received.
    const esc = (v: unknown): string => String(v).replace(/[&<]/g, c => ({ '&': '&amp;', '<': '&lt;' }[c]!));
    const rows = Object.entries(data).map(([k, v]) => `<tr><th>${esc(k)}</th><td>${esc(([] as unknown[]).concat(v).join(', '))}</td></tr>`).join('');
    return send(200, `<!doctype html><title>Thank you</title><h1>Thank you</h1><p>Received:</p><table>${rows}</table>`);
  }
  // The login task: a session cookie, then the account page.
  if (url.pathname === '/login' && req.method === 'POST') {
    const { user, password } = await body(req);
    if (user === 'agent' && password === 'p@ss w0rd!') return send(303, '', 'text/plain', { location: '/account.html', 'set-cookie': `session${port}=${token}; path=/` });
    return send(303, '', 'text/plain', { location: '/login.html?error=1' });
  }
  // The account page shows the name as saved, so checking it shows the save worked.
  if (url.pathname === '/account.html') {
    if (!(req.headers.cookie ?? '').includes(`session${port}=${token}`)) return send(303, '', 'text/plain', { location: '/login.html' });
    const value = display.replace(/[&"<]/g, c => ({ '&': '&amp;', '"': '&quot;', '<': '&lt;' }[c]!));
    return send(200, readFileSync(join(root, 'account.html'), 'utf8').replace('value="agent"', `value="${value}"`));
  }
  // The sign-up task: checked on the server, errors shown on the form again.
  if (url.pathname === '/signup' && req.method === 'POST') {
    const d = await body(req);
    const errors: string[] = [];
    if (['ada', 'admin', 'agent'].includes((d.username ?? '').trim().toLowerCase())) errors.push(`The username "${d.username.trim()}" is taken.`);
    if (!(d.username ?? '').trim()) errors.push('Choose a username.');
    if ((d.password ?? '').length < 12 || !/\d/.test(d.password ?? '')) errors.push('The password needs at least 12 characters, one of them a digit.');
    if (!/^[^@\s]+@[^@\s]+\.[a-z]+$/i.test(d.email ?? '')) errors.push('Enter a valid email address.');
    if (d.terms !== 'yes') errors.push('You must accept the terms.');
    if (errors.length) return send(303, '', 'text/plain', { location: '/signup.html?' + new URLSearchParams({ errors: errors.join('|'), username: d.username ?? '', email: d.email ?? '' }) });
    appendFileSync(join(out, 'submissions.jsonl'), JSON.stringify({ task: 'signup', at: new Date().toISOString(), data: { username: d.username, password: d.password, email: d.email } }) + '\n');
    return send(200, `<!doctype html><title>Welcome</title><h1>Welcome, ${d.username.replace(/[&<]/g, '')}</h1><p>Your account is ready.</p>`);
  }
  // The download task: a file the browser saves.
  if (url.pathname === '/reports/march.csv') {
    return send(200, 'item,amount\nrent,1200\npower,85\nwater,40\ninternet,55\ntotal,1380\n', 'text/csv', { 'content-disposition': 'attachment; filename="report-march.csv"' });
  }
  // The CRM app routes in the page (pushState): every /app/... path is the app.
  const path = url.pathname === '/' ? 'index.html' : url.pathname.startsWith('/app/') ? 'app.html' : url.pathname;
  const file = normalize(join(root, path));
  if (!file.startsWith(root) || !existsSync(file) || statSync(file).isDirectory()) return send(404, '<!doctype html><title>Not found</title><h1>Not found</h1>');
  send(200, readFileSync(file), types[extname(file)] ?? 'application/octet-stream');
}).listen(Number(port), '0.0.0.0');
