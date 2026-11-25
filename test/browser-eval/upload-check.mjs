#!/usr/bin/env node
// Scripted checks of misu-ai-browser's upload, no model involved: a file
// input, a button that opens the file chooser (in the page and in a
// cross-site frame opened from a menu), the files given before the target,
// and the refusals (a plain click on such a button, a button that opens no
// chooser, two files for a one-file chooser). Uses the eval's site and the
// agent seat's Brave, in a tab set of its own; about 20 s.
//   node upload-check.mjs
import { spawn, execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const here = new URL('.', import.meta.url).pathname;
const tool = new URL('../../modules/wm/bin/misu-ai-browser', import.meta.url).pathname;
const essay = join(here, 'fixtures/essay.txt');
const text = readFileSync(essay, 'utf8').trim();
const out = mkdtempSync(join(tmpdir(), 'upload-check-'));
const port = 20000 + Math.floor(Math.random() * 20000);
const site = `http://localhost:${port}`;
const env = { ...process.env, MISU_BROWSER_STATE: `upload-check-${process.pid}`, MISU_BROWSER_LOG: '' };
const server = spawn(process.execPath, [join(here, 'server.mjs'), String(port), out], { stdio: 'ignore' });

// A command's exit status and what it printed.
const b = (...a) => {
  try { return { ok: true, out: execFileSync(tool, a, { env, encoding: 'utf8', timeout: 60000, stdio: ['ignore', 'pipe', 'pipe'] }) }; }
  catch (e) { return { ok: false, out: `${e.stdout ?? ''}${e.stderr ?? ''}` }; }
};
const files = () => { try { return JSON.parse(b("eval", '[...document.querySelector("#input").files].map(f => f.name).join(",")').out); } catch { return null; } };
let failed = 0;
const check = (name, pass, detail) => {
  console.log(`${pass ? 'ok  ' : 'FAIL'} ${name}${pass ? '' : `\n     ${String(detail).trim().replaceAll('\n', '\n     ')}`}`);
  if (!pass) failed++;
};

try {
  for (let i = 0; i < 50 && !b('open', `${site}/picker.html`).ok; i++) await new Promise(r => setTimeout(r, 100));

  let r = b('upload', '#input', essay);
  check('a file input takes the file', r.ok && files() === 'essay.txt', r.out);

  b('reload');
  r = b('upload', 'text:Browse', essay);
  check('a button that opens the chooser takes the file', r.ok && /opened a file chooser/.test(r.out) && files() === 'essay.txt', r.out);

  b('reload');
  r = b('click', 'text:Browse');
  check('a plain click on it fails, pointing to upload', !r.ok && /opens a file chooser.*upload/.test(r.out), r.out);

  r = b('upload', 'text:Browse', essay, essay);
  check('two files for a one-file chooser fail', !r.ok && /takes one file/.test(r.out), r.out);

  r = b('upload', 'text:Insert files', essay);
  check('a target that opens no chooser fails', !r.ok && /opened no file chooser/.test(r.out), r.out);

  r = b('upload', join(here, 'fixtures/nope.txt'), 'text:Browse');
  check('a missing file fails', !r.ok && /no file/.test(r.out), r.out);

  // The menu, the cross-site picker frame, the files given first.
  b('goto', `${site}/upload.html`);
  b('click', 'text:+ Add');
  b('click', 'text:File');
  r = b('upload', essay, 'text:Browse');
  check('in a cross-site frame, files first', r.ok && /essay\.txt \(attached\)/.test(b('text').out), r.out);
  b('click', 'text:Turn in');
  const subs = existsSync(join(out, 'submissions.jsonl')) ? readFileSync(join(out, 'submissions.jsonl'), 'utf8').trim().split('\n').map(l => JSON.parse(l).data) : [];
  check('the page submits the file and its contents', subs.length === 1 && subs[0].filename === 'essay.txt' && subs[0].content === text, JSON.stringify(subs));
} finally {
  b('close-tab');
  server.kill();
  rmSync(out, { recursive: true, force: true });
}
console.log(failed ? `${failed} failed` : 'all passed');
process.exit(failed ? 1 : 0);
