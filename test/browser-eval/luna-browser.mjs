// Subscription-backed Luna experiment. The fixture runner owns browser state and cleanup.
import { spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { checkoutReview } from './checkout-review.mjs';

export const browserBoundedScan = process.env.EVAL_BROWSER_BOUNDED_SCAN === '1';
export const browserHostOpen = process.env.EVAL_BROWSER_HOST_OPEN !== '0';
export const browserTextArgs = process.env.EVAL_BROWSER_TEXT_ARGS === '1';
export const browserTextOutput = process.env.EVAL_BROWSER_TEXT_OUTPUT === '1';
export const browserHostClose = process.env.EVAL_BROWSER_HOST_CLOSE !== '0';
export const browserCheckoutReview = process.env.EVAL_BROWSER_CHECKOUT_REVIEW === '1';

const actions = ['open', 'snapshot', 'text', 'click', 'form', 'scroll_find', 'scan', 'close'];
const browserTool = {
  type: 'function',
  name: 'browser',
  description: 'Read or act in your fixture tab. '
    + (browserHostOpen ? 'Open the requested page only if it is not already open. ' : 'Use open first. ')
    + 'Use control numbers from the latest observation. Form fields may be filled and submitted together.',
  strict: false,
  parameters: {
    type: 'object',
    additionalProperties: false,
    required: ['action'],
    properties: {
      action: { type: 'string', enum: browserHostClose ? actions.filter(action => action !== 'close') : actions },
      url: { type: 'string', description: 'Actual fixture URL, for open.' },
      control: { type: 'integer', description: 'Control number, for click.' },
      fields: {
        type: 'array',
        items: {
          type: 'object', additionalProperties: false, required: ['control', 'value'],
          properties: { control: { type: 'integer' }, value: { type: 'string' } },
        },
        description: 'Form values. Use on or off for checkboxes. For a radio group, send only the chosen control as on. '
          + 'If [8] is the chosen radio and [5] is Next, use action=form, fields=[{control:8,value:"on"}], submit=5 in one call.',
      },
      submit: { type: 'integer', description: 'Submit control number, if submitting a form.' },
      confirm: { type: 'boolean', description: 'Accept the expected confirmation dialog on click or form.' },
      find: { type: 'string', description: 'Text to find in the snapshot, scan, or scroll_find.' },
      via: { type: 'array', items: { type: 'string' }, description: 'Observed page labels to visit during a scan.' },
      ...(browserBoundedScan && {
        next: { type: 'string', description: 'For scan, the exact label of the control that repeatedly advances the view.' },
        until: { type: 'string', description: 'For scan with next, visible destination text. The scan stops there or after four clicks.' },
      }),
    },
  },
};

const textToolDescription = 'Send one browser command. Use open, click, form, snapshot, text, scroll-find, scan, or close. ' +
  'Example commands: form 1="Ada Lovelace" 2=on --submit=5; click 3 --dialog=accept. ' +
  'Quote values with spaces. Use actual addresses and current control numbers.';
const textToolSchema = {
  type: 'object', additionalProperties: false, required: ['command'],
  properties: { command: { type: 'string', description: 'One browser command, with no shell operators.' } },
};

function parseTextCommand(command) {
  if (typeof command !== 'string' || /[\r\n]/.test(command)) throw Error('Provide one browser command.');
  const words = command.trim().match(/(?:[^\s"']+|"[^"]*"|'[^']*')+/g) ?? [];
  if (words.join('').replace(/\s/g, '') !== command.replace(/\s/g, '')) throw Error('Unmatched quote in the command.');
  const [verb, ...args] = words.map(word => word.replace(/"([^"]*)"|'([^']*)'/g, (_, double, single) => double ?? single));
  const action = verb?.replaceAll('-', '_');
  if (action === 'open' && args.length === 1) return { action, url: args[0] };
  if ((action === 'close' || action === 'text') && args.length === 0) return { action };
  if (action === 'snapshot' && (args.length === 0 || args.length === 1 && args[0].startsWith('--find='))) {
    return { action, find: args[0]?.slice(7) };
  }
  if (action === 'scroll_find' && args.length === 1) return { action, find: args[0] };
  if (action === 'scan' && args.length === 2 && args[1].startsWith('--via=')) {
    return { action, find: args[0], via: args[1].slice(6).split('|') };
  }
  if (action === 'click' && (args.length === 1 || args.length === 2 && args[1] === '--dialog=accept')) {
    return { action, control: Number(args[0]), confirm: args.length === 2 };
  }
  if (action === 'form') {
    const fields = [];
    let submit;
    let confirm = false;
    for (const arg of args) {
      if (arg === '--dialog=accept' && !confirm) confirm = true;
      else if (/^--submit=\d+$/.test(arg) && submit == null) submit = Number(arg.slice(9));
      else {
        const field = /^(\d+)=(.*)$/.exec(arg);
        if (!field) throw Error('Use form fields such as 1="Ada Lovelace" and --submit=5.');
        fields.push({ control: Number(field[1]), value: field[2] });
      }
    }
    return { action, fields, submit, confirm };
  }
  throw Error('Unsupported browser command or arguments.');
}

const instructions = readFileSync(new URL('./luna-browser.md', import.meta.url), 'utf8').trim();

const actionHints = `Use the previous action's returned controls and feedback. Take a new snapshot only when it omitted details you need.
When you can see both a selected option's control and the Next button, use one form call with the option set to on and the Next control as submit. Compare all eligible options before choosing.
On a reviewed final action whose confirmation is expected, set confirm to true on the first click.`;

function control(number) {
  if (!Number.isSafeInteger(number) || number < 1) throw Error('Use a positive control number from the current page.');
  return String(number);
}

function search(value) {
  if (typeof value !== 'string' || !value.trim() || value.startsWith('-')) throw Error('Use nonempty search text.');
  return value;
}

function browserCommand(args, origin) {
  const confirm = args.confirm === true ? ['--dialog=accept'] : [];
  switch (args.action) {
    case 'open': {
      const url = new URL(args.url);
      if (url.origin !== origin || url.username || url.password) throw Error('Open only the supplied fixture origin.');
      return ['open', url.href, '--brief'];
    }
    case 'snapshot': return ['snapshot', '--brief', ...(args.find ? [`--find=${search(args.find)}`] : [])];
    case 'text': return ['text'];
    case 'click': return ['click', control(args.control), '--brief', ...confirm];
    case 'form': {
      const fields = (args.fields ?? []).map(field => {
        if (typeof field.value !== 'string') throw Error('Form values must be strings.');
        return `${control(field.control)}=${field.value}`;
      });
      if (args.submit != null) fields.push(`--submit=${control(args.submit)}`);
      if (!fields.length) throw Error('Provide field values or a submit control.');
      return ['form', ...fields, '--brief', ...confirm];
    }
    case 'scroll_find': return ['scroll-find', search(args.find), '--brief'];
    case 'scan':
      if (browserBoundedScan && (args.next != null || args.until != null)) {
        if (args.find != null || args.via != null) throw Error('Use next and until together, or find and via together.');
        return ['scan', `--next=${search(args.next)}`, `--until=text:${search(args.until)}`, '--limit=4', '--brief'];
      }
      return ['scan', search(args.find), `--via=${args.via.map(search).join('|')}`, '--brief'];
    case 'close':
      if (browserHostClose) throw Error('The host closes the tab when this turn ends.');
      return ['close-tab'];
    default: throw Error('Unknown browser action.');
  }
}

export async function startBrowserWorker() {
  const child = spawn('codex', ['app-server', '--disable', 'apps', '--disable', 'plugins',
    '--disable', 'multi_agent', '--disable', 'multi_agent_v2', '--disable', 'shell_tool',
    '--disable', 'unified_exec', '--enable', 'omit_skill_descriptions', '--enable', 'skip_host_skill_discovery'],
  { stdio: ['pipe', 'pipe', 'inherit'] });
  const pending = new Map();
  const active = new Map();
  let nextId = 0;
  let shutdownError;
  const tell = message => child.stdin.write(JSON.stringify(message) + '\n');
  const request = (method, params) => new Promise((resolve, reject) => {
    if (shutdownError) { reject(shutdownError); return; }
    const id = ++nextId;
    pending.set(id, { resolve, reject });
    tell({ id, method, params });
  });

  const stop = error => {
    shutdownError ??= error;
    for (const call of pending.values()) call.reject(error);
    pending.clear();
    for (const worker of active.values()) worker.finish({ status: 'failed', error: { message: error.message } });
  };
  child.on('error', stop);
  child.on('exit', () => stop(Error('Codex App Server exited.')));
  child.stdin.on('error', stop);

  createInterface({ input: child.stdout }).on('line', async line => {
    const { id, method, params, result, error } = JSON.parse(line);
    if (id != null && !method) {
      const call = pending.get(id);
      pending.delete(id);
      if (error) call?.reject(Error(error.message));
      else call?.resolve(result);
      return;
    }
    const worker = active.get(params?.threadId);
    if (id != null) {
      if (method !== 'item/tool/call' || params.tool !== 'browser' || !worker) {
        tell({ id, error: { code: -32601, message: 'This fixture worker only accepts browser calls.' } });
        return;
      }
      let output;
      try {
        const args = browserTextArgs ? parseTextCommand(params.arguments.command) : params.arguments;
        const call = browserCommand(args, worker.origin);
        const pending = worker.perform(call);
        worker.inFlight.add(pending);
        try { output = await pending; }
        finally { worker.inFlight.delete(pending); }
      } catch (error) {
        output = { error: error.message };
      }
      const text = browserTextOutput
        ? [output.stdout?.trimEnd(), output.error && `Error: ${output.error}`].filter(Boolean).join('\n')
        : JSON.stringify(output);
      tell({ id, result: { success: !output.error, contentItems: [{ type: 'inputText', text }] } });
      worker.record({ type: 'item.completed', item: { type: 'command_execution' } });
      return;
    }
    if (!worker) return;
    if (method === 'thread/tokenUsage/updated') {
      const usage = params.tokenUsage.total;
      worker.firstInput ??= params.tokenUsage.last.inputTokens;
      worker.usage = usage;
    } else if (method === 'item/completed' && params.item.type === 'agentMessage') {
      worker.record({ type: 'item.completed', item: { type: 'agent_message', text: params.item.text } });
    } else if (method === 'turn/completed') {
      worker.finish(params.turn);
    }
  });

  try {
    await request('initialize', {
      clientInfo: { name: 'misu_browser_eval', version: '0.1.0' },
      capabilities: { experimentalApi: true },
    });
    tell({ method: 'initialized' });
  } catch (error) {
    child.kill();
    throw error;
  }

  return {
    close: () => child.kill(),
    async run({ model, task, taskId, origin, work, timeout, callBrowser, record }) {
      const notes = browserHostClose ? instructions : instructions.replace(
        'then report the result. The host closes the tab', 'and close the tab when finished',
      );
      const { thread } = await request('thread/start', {
        model, cwd: work, ephemeral: true, sandbox: 'read-only', approvalPolicy: 'never',
        ...(process.env.EVAL_BROWSER_NO_ENV === '1' && { environments: [] }),
        baseInstructions: 'You are a browser fixture worker. Use the supplied browser function.',
        developerInstructions: [
          notes, process.env.EVAL_BROWSER_ACTION_HINTS === '1' ? actionHints : '',
          browserBoundedScan && !browserTextArgs
            ? 'To reach known text by repeatedly using the same navigation control, use scan with next set to its observed label and until set to the destination text. Then inspect the destination and choose the intended control.'
            : '',
        ].filter(Boolean).join('\n'),
        dynamicTools: [{
          type: browserTool.type, name: browserTool.name,
          description: browserTextArgs
            ? (browserHostClose ? textToolDescription.replace(', or close', '') : textToolDescription)
            : browserTool.description,
          inputSchema: browserTextArgs ? textToolSchema : browserTool.parameters,
        }],
      });
      const controller = new AbortController();
      const review = browserCheckoutReview && taskId === 'wizard' ? checkoutReview() : null;
      const worker = {
        origin, record, inFlight: new Set(),
        async perform(args) {
          const signal = controller.signal;
          signal.throwIfAborted();
          if (review?.checks(args)) {
            const evidence = await callBrowser(['text'], signal);
            signal.throwIfAborted();
            const error = evidence.error ?? review.verify(evidence.stdout);
            record({ type: 'review.checked', blocked: Boolean(error) });
            if (error) return { error, stdout: evidence.stdout };
          }
          const output = await callBrowser(args, signal);
          review?.observe(output.stdout);
          return output;
        },
      };
      const completed = new Promise(resolve => { worker.finish = resolve; });
      active.set(thread.id, worker);
      let timer;
      try {
        const { turn } = await request('turn/start', {
          threadId: thread.id, effort: 'low', input: [{ type: 'text', text: task, text_elements: [] }],
        });
        timer = setTimeout(() => {
          controller.abort();
          request('turn/interrupt', { threadId: thread.id, turnId: turn.id }).catch(() => {});
          worker.finish({ status: 'timed out' });
        }, timeout);
        const result = await completed;
        const usage = worker.usage;
        if (usage) record({
          type: 'turn.completed', firstInput: worker.firstInput, usage: {
            input_tokens: usage.inputTokens, cached_input_tokens: usage.cachedInputTokens,
            cache_write_input_tokens: usage.cacheWriteInputTokens, output_tokens: usage.outputTokens,
          },
        });
        if (result.status !== 'completed') throw Error(result.error?.message ?? `Codex turn ${result.status}`);
      } finally {
        clearTimeout(timer);
        active.delete(thread.id);
        controller.abort();
        await Promise.allSettled(worker.inFlight);
        await request('thread/unsubscribe', { threadId: thread.id }).catch(() => {});
      }
    },
  };
}
