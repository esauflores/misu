// The task agents' `claude -p` arguments for no thinking: `--thinking
// disabled` when this Claude Code takes it, else nothing.
//
// The flag is not in `claude --help`. With tools, Haiku still thinks, but in
// the A/B tests of 2026-12-02 the cost index was 4–6% lower with it, in all
// four task agents (test/browser-eval/OPTIMIZATIONS.md). A Claude Code
// without the flag would refuse the whole call, so ask it first: a wrong
// value fails at once, with no API call, and lists the values it takes. The
// answer is kept per Claude Code install (its real path holds the version).
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

export function noThinking() {
  try {
    const bin = realpathSync(execFileSync('sh', ['-c', 'command -v claude'], { encoding: 'utf8' }).trim());
    const dir = join(process.env.XDG_STATE_HOME || join(process.env.HOME, '.local/state'), 'misu');
    const file = join(dir, 'claude-thinking.json');
    let known = {};
    try { known = JSON.parse(readFileSync(file, 'utf8')); } catch { /* none yet */ }
    if (!(bin in known)) {
      const r = spawnSync(bin, ['-p', 'x', '--thinking', 'misu-probe'], { encoding: 'utf8', timeout: 20000 });
      known[bin] = /\bdisabled\b/.test(`${r.stdout}${r.stderr}`);
      mkdirSync(dir, { recursive: true });
      writeFileSync(file, JSON.stringify(known));
    }
    return known[bin] ? ['--thinking', 'disabled'] : [];
  } catch { return []; }
}
