// Subscription-backed Luna worker. The runner owns the fixture and Zed instance.
import { execFileSync, spawn } from 'node:child_process';
import { readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { isAbsolute, resolve, sep } from 'node:path';
import { createInterface } from 'node:readline';

export const hostState = process.env.EVAL_ZED_HOST_STATE !== '0';

const tool = (name, description, properties, required) => ({
  name, description, inputSchema: { type: 'object', additionalProperties: false, properties, required },
});
const string = { type: 'string' };
const tools = [
  tool('zed', 'Run one Zed operation. Open lists tabs in order, with the last showing. Split takes left then right. Use absolute paths with optional :line suffixes. An ok receipt is final.',
    { action: { type: 'string', enum: ['open', 'new_window', 'split', 'close', 'state', 'quit'] }, paths: { type: 'array', items: string } }, ['action']),
  tool('find', 'Search the project for literal text and return matching lines.', { text: string }, ['text']),
  tool('read', 'Read a project file with line numbers.', { file: string }, ['file']),
  tool('edit', 'Replace one unique exact string in a project file. Returns the changed line number.', { file: string, old: string, replacement: string }, ['file', 'old', 'replacement']),
];

function fixturePath(file, roots) {
  if (typeof file !== 'string' || !isAbsolute(file)) throw Error('Provide an absolute fixture path.');
  const path = realpathSync(file);
  if (!roots.some(root => path === root || path.startsWith(root + sep))) throw Error('Use only fixture paths.');
  return path;
}

function perform(name, args, { zed, env, roots }) {
  if (name === 'zed') {
    const paths = (args.paths ?? []).map(path => {
      const [, file, suffix = ''] = /^(.*?)(:\d+(?::\d+)?)?$/.exec(path);
      return fixturePath(file, roots) + suffix;
    });
    let command;
    switch (args.action) {
      case 'state':
      case 'quit':
        if (paths.length === 0) command = [args.action];
        break;
      case 'open':
        if (paths.length) command = paths;
        break;
      case 'new_window':
        if (paths.length === 1) command = ['-n', ...paths];
        break;
      case 'split':
        if (paths.length === 2) command = ['split', ...paths];
        break;
      case 'close':
        if (paths.length) command = ['close', ...paths];
        break;
    }
    if (!command) throw Error('Invalid Zed operation or number of paths.');
    return execFileSync(zed, command, { env, encoding: 'utf8', timeout: 25000 }).trim();
  }
  if (name === 'find') {
    if (!args.text) throw Error('Provide literal search text.');
    try {
      return execFileSync('rg', ['-nF', '-g', '!target', '--', args.text, roots[0]], { encoding: 'utf8', timeout: 5000 }).trim();
    } catch (error) {
      if (error.status === 1) return 'No matches.';
      throw error;
    }
  }
  if (name !== 'read' && name !== 'edit') throw Error('Unknown tool.');
  const file = fixturePath(resolve(roots[0], args.file), roots.slice(0, 1));
  const source = readFileSync(file, 'utf8');
  if (name === 'read') return source.split('\n').map((line, index) => `${index + 1} ${line}`).join('\n');
  const index = source.indexOf(args.old);
  if (!args.old || typeof args.replacement !== 'string' || index < 0 || source.indexOf(args.old, index + 1) >= 0) {
    throw Error('Provide a unique exact string and its replacement.');
  }
  writeFileSync(file, source.slice(0, index) + args.replacement + source.slice(index + args.old.length));
  return `${file}:${source.slice(0, index).split('\n').length} edited`;
}

export async function startZedWorker() {
  const child = spawn('codex', ['app-server', '--disable', 'apps', '--disable', 'plugins',
    '--disable', 'multi_agent', '--disable', 'multi_agent_v2', '--disable', 'shell_tool',
    '--disable', 'unified_exec', '--enable', 'omit_skill_descriptions', '--enable', 'skip_host_skill_discovery'],
  { stdio: ['pipe', 'pipe', 'inherit'] });
  const pending = new Map();
  let id = 0, failure, worker;
  const tell = message => child.stdin.write(JSON.stringify(message) + '\n');
  const request = (method, params) => new Promise((resolve, reject) => {
    if (failure) { reject(failure); return; }
    pending.set(++id, { resolve, reject });
    tell({ id, method, params });
  });
  const stop = error => {
    failure ??= error;
    for (const call of pending.values()) call.reject(error);
    pending.clear();
    worker?.finish({ status: 'failed', error: { message: error.message } });
    child.kill();
  };
  child.on('error', stop);
  child.on('exit', () => stop(Error('Codex App Server exited.')));
  child.stdin.on('error', stop);

  createInterface({ input: child.stdout }).on('line', line => {
    const { id, method, params, result, error } = JSON.parse(line);
    if (id != null && !method) {
      const call = pending.get(id);
      pending.delete(id);
      if (error) call?.reject(Error(error.message));
      else call?.resolve(result);
      return;
    }
    const current = worker && params?.threadId === worker.threadId ? worker : null;
    if (id != null) {
      if (method !== 'item/tool/call' || !current) {
        tell({ id, error: { code: -32601, message: 'No active Zed tool call.' } });
        return;
      }
      let text, success = false;
      try {
        text = perform(params.tool, params.arguments, current);
        success = true;
      } catch (error) {
        text = [error.stdout?.trim(), error.stderr?.trim()].filter(Boolean).join('\n') || error.message;
      }
      current.record({ type: 'zed.tool', tool: params.tool, arguments: params.arguments, success, output: text });
      tell({ id, result: { success, contentItems: [{ type: 'inputText', text }] } });
    } else if (current && method === 'thread/tokenUsage/updated') {
      const usage = params.tokenUsage.total;
      if (usage.inputTokens > (current.usage?.inputTokens ?? 0)) {
        current.requests++;
        current.firstWrite ??= params.tokenUsage.last.cacheWriteInputTokens ?? 0;
        current.record({ type: 'model.usage', usage: params.tokenUsage.last });
      }
      current.usage = usage;
    } else if (current && method === 'item/completed' && params.item.type === 'agentMessage') {
      current.report = params.item.text;
    } else if (current && method === 'turn/completed') {
      current.finish(params.turn);
    }
  });

  try {
    await request('initialize', { clientInfo: { name: 'misu_zed_eval', version: '0.1.0' }, capabilities: { experimentalApi: true } });
    tell({ method: 'initialized' });
  } catch (error) {
    child.kill();
    throw error;
  }

  return {
    close: () => child.kill(),
    async run({ model, task, zed, env, roots, timeout, record }) {
      let timer, threadId;
      try {
        if (hostState) task += '\n\nCurrent Zed state:\n' + perform('zed', { action: 'state' }, { zed, env, roots });
        const behavior = hostState ? 'The task includes the initial Zed state. Use it directly, including when it says not running. Call state only if you need fresh information after an operation.' : 'Get the current Zed state with the state action before acting.';
        timer = setTimeout(() => stop(Error('Codex turn timed out.')), timeout);
        const { thread } = await request('thread/start', {
          model, cwd: roots[0], ephemeral: true, sandbox: 'read-only', approvalPolicy: 'never',
          environments: [], baseInstructions: 'You are a Zed fixture worker. Use the supplied tools.',
          developerInstructions: `${behavior} Keep existing windows and tabs unless asked to close them.
To show a definition, first call find with the symbol, then open the definition's file at the matched line. Opening only the project does not show a definition.
For a requested exact edit, find the old text if needed, then call edit. Open or split the changed files at the lines returned by edit.
Leave any trust prompt to the user. An ok receipt confirms only that operation. Continue until all requested operations are done, then report briefly.`,
          dynamicTools: tools,
        });
        threadId = thread.id;
        const completed = new Promise(finish => {
          worker = { threadId, zed, env, roots, record, finish, requests: 0 };
        });
        await request('turn/start', { threadId, effort: 'low', input: [{ type: 'text', text: task, text_elements: [] }] });
        const turn = await completed;
        if (turn.status !== 'completed') throw Error(turn.error?.message ?? `Codex turn ${turn.status}`);
        return 0;
      } catch (error) {
        record({ type: 'zed.worker_error', error: error.message });
        return 1;
      } finally {
        const usage = worker?.usage;
        record({
          type: 'result', result: worker?.report, num_turns: worker?.requests,
          firstWrite: worker?.firstWrite,
          ...(usage && { usage: {
            input_tokens: usage.inputTokens - usage.cachedInputTokens - (usage.cacheWriteInputTokens ?? 0),
            cache_read_input_tokens: usage.cachedInputTokens,
            cache_creation_input_tokens: usage.cacheWriteInputTokens ?? 0,
            output_tokens: usage.outputTokens,
          } }),
        });
        worker = null;
        if (threadId) await request('thread/unsubscribe', { threadId }).catch(() => {});
        clearTimeout(timer);
      }
    },
  };
}
