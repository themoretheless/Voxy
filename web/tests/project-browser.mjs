// Keep the game assertions independent of the browser's input service.
// Touch sequences use the Chromium driver, which exposes multi-contact input.
import {connect} from './project-driver.mjs';
import {createRequire} from 'node:module';
import assert from 'node:assert/strict';
import {writeFileSync} from 'node:fs';

const ready = "document.querySelector('#package')?.disabled === false";

// The simulation clock is driven manually by the tests. Retain the browser's
// compositor clock separately so a screenshot cannot race a queued GPU submit.
function instrumentCapture(source) {
  if (!source) return 'window.waitForPresentation = () => true;';
  return `(() => {
    const frame = requestAnimationFrame.bind(window);
    let queue;
    if (window.GPUQueue) {
      const submit = GPUQueue.prototype.submit;
      GPUQueue.prototype.submit = function(commands) {
        const result = submit.call(this, commands);
        queue = this;
        return result;
      };
    }
    window.waitForPresentation = async () => {
      if (queue) await queue.onSubmittedWorkDone();
      await new Promise(resolve => frame(() => frame(() => resolve(true))));
    };
  })();\n` + source;
}

export async function projectBrowser(driver, touch = false) {
  if (driver === 'webkit' || driver === 'firefox') {
    assert.ok(!touch, 'Use the Chromium runner for multi-contact input');
    return playwrightBrowser(driver);
  }
  const {ws, errors, send, evaluate, waitFor} = await connect(driver);
  return {
    errors, evaluate, waitFor,
    async open(url, source = '') {
      await send('Runtime.enable');
      await send('Page.enable');
      const {identifier} = await send('Page.addScriptToEvaluateOnNewDocument', {source: instrumentCapture(source)});
      if (touch) {
        await send('Emulation.setDeviceMetricsOverride', {
          width: 420, height: 820, deviceScaleFactor: 2, mobile: true,
        });
        await send('Emulation.setTouchEmulationEnabled', {enabled: true, maxTouchPoints: 3});
      }
      await send('Page.navigate', {url});
      await send('Page.bringToFront');
      await waitFor(ready);
      await send('Page.removeScriptToEvaluateOnNewDocument', {identifier});
    },
    async load(file) {
      const {root} = await send('DOM.getDocument');
      const {nodeId} = await send('DOM.querySelector', {nodeId: root.nodeId, selector: '#package'});
      await send('DOM.setFileInputFiles', {nodeId, files: [file]});
    },
    async click(x, y) {
      await send('Input.dispatchMouseEvent', {type:'mousePressed', x, y, button:'left', clickCount:1, buttons:1});
      await send('Input.dispatchMouseEvent', {type:'mouseReleased', x, y, button:'left', clickCount:1, buttons:0});
    },
    async key(code, key, windowsVirtualKeyCode, pressed) {
      await send('Input.dispatchKeyEvent', {
        type: pressed ? 'rawKeyDown' : 'keyUp', code, key, windowsVirtualKeyCode,
      });
    },
    resizeTouch(width, height) {
      assert.ok(touch);
      return send('Emulation.setDeviceMetricsOverride', {
        width, height, deviceScaleFactor: 2, mobile: true,
      });
    },
    touch(type, touchPoints) {
      return send('Input.dispatchTouchEvent', {type, touchPoints});
    },
    async capture(path, clip) {
      await evaluate('window.waitForPresentation()');
      const {data} = await send('Page.captureScreenshot', clip ? {clip} : {});
      writeFileSync(path, Buffer.from(data, 'base64'));
      return data;
    },
    async close() {
      try {
        if (touch) {
          await send('Emulation.setTouchEmulationEnabled', {enabled: false});
          await send('Emulation.clearDeviceMetricsOverride');
        }
      } finally { ws.close(); }
    },
  };
}

async function playwrightBrowser(driver) {
  // Optional dependency only for the WebKit and Firefox runner.
  const pw = createRequire(import.meta.url)('playwright-core');
  const headless = process.env.VOXY_WEB_HEADED !== '1';
  const browser = await pw[driver].launch({headless});
  try {
    // Match the physical canvas used by the Chromium reference capture.
    const page = await browser.newPage({viewport: {width:1280, height:900}});
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    if (process.env.VOXY_WEB_TRACE === '1') {
      page.on('console', msg => console.error(msg.type(), msg.text().slice(0, 300)));
      page.on('crash', () => console.error('Page crashed'));
      page.on('pageerror', e => console.error('Page error', e.message));
      page.on('framenavigated', frame => console.error('Loaded', frame.url()));
    }
    const evaluate = expression => page.evaluate(expression);
    async function waitFor(expression) {
      // The game owns requestAnimationFrame during playback.
      for (let i = 0; i < 120; i++) {
        if (await evaluate(expression)) return;
        await new Promise(resolve => setTimeout(resolve, 250));
      }
      const context = await page.evaluate(() => ({
        status: document.querySelector('#status')?.textContent, visible: document.visibilityState,
        focused: document.hasFocus(), ticks: window.testRecovery?.ticks, frames: window.testRecovery?.frames,
        restored: !!window.testRecovery?.restored,
        replaced: window.testRecovery?.canvas !== document.querySelector('canvas'),
      }));
      throw Error('Timed out waiting for ' + expression + ' ' + JSON.stringify(context));
    }
    return {
      errors, evaluate, waitFor,
      async open(url, source = '') {
        assert.equal(new URL(url).hostname, '127.0.0.1');
        await page.addInitScript({content:instrumentCapture(source)});
        await page.goto(url);
        await page.bringToFront();
        await waitFor(ready + " || document.querySelector('#status')?.textContent.startsWith('Voxy could not start.')");
        if (!await evaluate(ready)) throw Error(await page.textContent('#status'));
        console.error(JSON.stringify({
          browser: driver, headless, version: browser.version(),
          webgpu: await evaluate('!!navigator.gpu'),
          backend: await evaluate("document.querySelector('#game').dataset.backend"),
        }));
      },
      load: file => page.setInputFiles('#package', file),
      click: (x, y) => page.mouse.click(x, y),
      async key(code, key, _vk, pressed) {
        const value = code === 'Space' ? 'Space' : key;
        if (pressed) await page.keyboard.down(value);
        else await page.keyboard.up(value);
      },
      async capture(path, rect) {
        await evaluate('window.waitForPresentation()');
        const clip = rect && {x:rect.x, y:rect.y, width:rect.width, height:rect.height};
        return (await page.screenshot({path, clip})).toString('base64');
      },
      close: () => browser.close(),
    };
  } catch (error) {
    await browser.close();
    throw error;
  }
}
