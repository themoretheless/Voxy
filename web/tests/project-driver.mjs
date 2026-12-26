import assert from 'node:assert/strict';

// Only use the disposable blank page created by the local test runner.
export async function connect(port) {
  assert.match(port, /^\d{1,5}$/);
  const base = '127.0.0.1:' + port;
  const targets = await (await fetch('http://' + base + '/json/list')).json();
  const pages = targets.filter(item => item.type === 'page');
  assert.equal(pages.length, 1, 'Use a fresh Chromium test profile with one blank tab');
  const [page] = pages;
  assert.equal(page.url, 'about:blank');
  assert.equal(new URL(page.webSocketDebuggerUrl).host, base);
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  const errors = [];
  const waiting = new Map();
  const trace = process.env.VOXY_WEB_TRACE === '1';
  let id = 0;
  await new Promise((resolve, reject) => {
    ws.addEventListener('open', resolve, {once:true});
    ws.addEventListener('error', () => reject(Error('Test socket failed to open')), {once:true});
  });
  ws.addEventListener('close', () => {
    for (const pending of waiting.values()) pending.reject(Error('Test socket closed'));
    waiting.clear();
  });
  ws.addEventListener('message', event => {
    const m = JSON.parse(event.data);
    if (m.id) waiting.get(m.id)?.resolve(m);
    if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails);
    if (trace && m.method === 'Runtime.consoleAPICalled') {
      console.error(m.params.type, ...m.params.args.map(x => x.value ?? x.description));
    }
  });

  async function send(method, params = {}) {
    const seq = ++id;
    if (trace) console.error(seq, method, (params.expression ?? '').trim().slice(0, 90));
    let timer;
    try {
      const reply = await new Promise((resolve, reject) => {
        timer = setTimeout(() => reject(Error('Timed out waiting for ' + method)), 60000);
        waiting.set(seq, {resolve, reject});
        ws.send(JSON.stringify({id:seq, method, params}));
      });
      assert.equal(reply.error, undefined, JSON.stringify(reply.error));
      return reply.result;
    } finally {
      clearTimeout(timer);
      waiting.delete(seq);
    }
  }

  async function evaluate(expression) {
    const result = await send('Runtime.evaluate', {expression,awaitPromise:true,returnByValue:true});
    assert.equal(result.exceptionDetails, undefined, JSON.stringify(result.exceptionDetails));
    return result.result.value;
  }

  async function waitFor(expression) {
    for (let attempt = 0; attempt < 120; attempt++) {
      if (await evaluate(expression)) return;
      await new Promise(resolve => setTimeout(resolve, 250));
    }
    throw Error('Timed out: ' + await evaluate("document.querySelector('#status')?.textContent"));
  }
  return {ws, errors, send, evaluate, waitFor};
}
