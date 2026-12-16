#!/usr/bin/env node
// Scripted checks of misu-ai-browser's actions that reach past the page,
// no model involved: upload (a file input, a button that opens the file
// chooser in the page and in a cross-site frame, a drop area, files given
// before the target, and the refusals), drag (HTML5 drag and drop, a slider
// by an offset), and print (a page's own Print saved as a PDF, in a frame
// and after a load; pdf). Uses the eval's site and the agent seat's Brave,
// in a tab set of its own; about 30 s.
//   node browser-check.mts
import { spawn, execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

type Answer = { ok: boolean; out: string };

const here = new URL('.', import.meta.url).pathname;
const tool = new URL('../../modules/wm/ai/misu-ai-browser', import.meta.url).pathname;
const essay = join(here, 'fixtures/essay.txt');
const text = readFileSync(essay, 'utf8').trim();
const out = mkdtempSync(join(tmpdir(), 'browser-check-'));
const port = 20000 + Math.floor(Math.random() * 20000);
const site = `http://localhost:${port}`;
const env = { ...process.env, MISU_BROWSER_STATE: `browser-check-${process.pid}`, MISU_BROWSER_LOG: '' };
const server = spawn(process.execPath, [join(here, 'server.mts'), String(port), out], { stdio: 'ignore' });

// A command's exit status and what it printed.
const b = (...a: string[]): Answer => {
  try { return { ok: true, out: execFileSync(tool, a, { env, encoding: 'utf8', timeout: 60000, stdio: ['ignore', 'pipe', 'pipe'] }) }; }
  catch (e: any) { return { ok: false, out: `${e.stdout ?? ''}${e.stderr ?? ''}` }; }
};
const value = (js: string): any => { try { return JSON.parse(b('eval', js).out); } catch { return null; } };
const files = (): any => value('[...document.querySelector("#input").files].map(f => f.name).join(",")');
const submitted = (task: string): Record<string, any>[] => existsSync(join(out, 'submissions.jsonl'))
  ? readFileSync(join(out, 'submissions.jsonl'), 'utf8').trim().split('\n').map(l => JSON.parse(l)).filter(s => s.task === task).map(s => s.data) : [];
// The PDF a command said it saved, and whether it is one.
const pdfIn = (said: string): string | undefined => /: (\/\S.*?\.pdf) \(\d+ pages?\)/.exec(said)?.[1];
const isPdf = (path: string | undefined): boolean => !!path && existsSync(path) && readFileSync(path).subarray(0, 5).toString() === '%PDF-';
const made: (string | undefined)[] = [];
let failed = 0;
const check = (name: string, pass: boolean, detail?: string): void => {
  console.log(`${pass ? 'ok  ' : 'FAIL'} ${name}${pass ? '' : `\n     ${String(detail).trim().replaceAll('\n', '\n     ')}`}`);
  if (!pass) failed++;
};

try {
  for (let i = 0; i < 50 && !b('open', `${site}/picker.html`).ok; i++) await new Promise(r => setTimeout(r, 100));

  console.log('upload');
  let r = b('upload', '#input', essay);
  check('a file input takes the file', r.ok && files() === 'essay.txt', r.out);

  b('reload');
  r = b('upload', 'text:Browse', essay);
  check('a button that opens the chooser takes the file', r.ok && /opened a file chooser/.test(r.out) && files() === 'essay.txt', r.out);

  b('reload');
  r = b('upload', essay);
  check("with no target, the page's one file input", r.ok && files() === 'essay.txt', r.out);

  b('reload');
  r = b('click', 'text:Browse');
  check('a plain click on it fails, pointing to upload', !r.ok && /opens a file chooser.*upload/.test(r.out), r.out);

  r = b('upload', 'text:Browse', essay, essay);
  check('two files for a one-file chooser fail', !r.ok && /takes one file/.test(r.out), r.out);

  r = b('upload', 'text:Insert files', essay);
  check('a target that takes no files fails', !r.ok && /opened no file chooser/.test(r.out), r.out);

  r = b('upload', 'text:Browse');
  check('a target with no file fails', !r.ok && /no file/.test(r.out), r.out);

  r = b('upload', join(here, 'fixtures/nope.txt'), 'text:Browse');
  check('a missing file fails', !r.ok && /no file/.test(r.out), r.out);

  b('goto', `${site}/upload.html`);
  b('click', 'text:+ Add');
  b('click', 'text:File');
  r = b('upload', essay, 'text:Browse');
  check('in a cross-site frame, files first', r.ok && /essay\.txt \(attached\)/.test(b('text').out), r.out);
  b('click', 'text:Turn in');
  let subs = submitted('upload');
  check('the page submits the file and its contents', subs.length === 1 && subs[0].filename === 'essay.txt' && subs[0].content === text, JSON.stringify(subs));

  b('goto', `${site}/dropzone.html`);
  r = b('upload', 'text:Drop files here', essay);
  check('a drop area takes the dropped file', r.ok && /dropped the file/.test(r.out) && /essay\.txt \(49 bytes\)/.test(r.out), r.out);
  b('reload');
  r = b('upload', essay);
  check('with no target, the area that says drop', r.ok && /essay\.txt \(49 bytes\)/.test(r.out), r.out);
  b('click', 'text:Send');
  subs = submitted('dropzone');
  check('and the page reads it', subs.length === 1 && subs[0].content === text, JSON.stringify(subs));

  console.log('drag');
  b('goto', `${site}/board.html`);
  r = b('drag', 'text:Fix login', 'text:Done');
  check('a card moves to another column (HTML5 drag)', r.ok && value('[...document.querySelectorAll("#done .card")].map(c => c.textContent).join()') === 'Fix login', r.out);
  for (const requested of ['7', '3', '10', '0', '7', '7']) {
    r = b('fill', requested, '1');
    check(`fill sets priority to ${requested}`, r.ok && value('document.querySelector("#knob").getAttribute("aria-valuenow")') === requested, r.out);
  }
  r = b('fill', '11', '1');
  check('out-of-range fill leaves the slider at 7', !r.ok && value('document.querySelector("#knob").getAttribute("aria-valuenow")') === '7', r.out);
  r = b('drag', '#knob', '--offset=-60,0');
  check('a slider moves by an offset', r.ok && /Priority: 5/.test(r.out), r.out);
  r = b('drag', 'text:Update docs');
  check('drag without where to fails', !r.ok && /--offset/.test(r.out), r.out);

  console.log('print');
  b('goto', `${site}/receipt.html`);
  r = b('click', 'text:Print receipt');
  let pdf = pdfIn(r.out); made.push(pdf);
  check("a page's Print is saved as a PDF, the tab still answering", r.ok && isPdf(pdf) && b('text').ok, r.out);
  const pdfText = ((): string | null => { try { return execFileSync('pdftotext', [pdf!, '-'], { encoding: 'utf8' }); } catch { return null; } })();
  check('with the print styles (no nav, no buttons)', pdfText === null || (/Total paid/.test(pdfText) && !/Home|Print receipt/.test(pdfText)), pdfText as string);
  r = b('upload', '#proof', pdf!);
  b('click', 'text:Submit claim');
  subs = submitted('print');
  check('and it uploads as a PDF', subs.length === 1 && subs[0].magic === '%PDF-', JSON.stringify(subs));

  const file = join(out, 'board.pdf');
  b('goto', `${site}/board.html`);
  r = b('pdf', file);
  check('pdf FILE saves the page there', r.ok && isPdf(file), r.out);

  b('eval', 'document.body.innerHTML = `<iframe srcdoc="<button onclick=print()>Frame print</button>"></iframe><a href="receipt.html">To receipt</a>`; 1');
  r = b('click', 'text:Frame print');
  pdf = pdfIn(r.out); made.push(pdf);
  check("a frame's Print is caught too", r.ok && isPdf(pdf), r.out);
  b('click', 'text:To receipt');
  r = b('click', 'text:Print receipt');
  pdf = pdfIn(r.out); made.push(pdf);
  check('and on a page loaded since', r.ok && isPdf(pdf), r.out);
} finally {
  b('close-tab');
  server.kill();
  for (const f of made) if (f) rmSync(f, { force: true });
  rmSync(out, { recursive: true, force: true });
}
console.log(failed ? `${failed} failed` : 'all passed');
process.exit(failed ? 1 : 0);
