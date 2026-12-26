import {projectBrowser} from './project-browser.mjs';
import {basename, resolve} from 'node:path';
import assert from 'node:assert/strict';

const [port, url, fixture, mode, screenshot] = process.argv.slice(2);
assert.ok(port && url && fixture && ['auto', 'retry'].includes(mode),
  'Usage: node project-recovery.mjs CDP_PORT|webkit|firefox GAME_URL GLTF_VPAK auto|retry [SCREENSHOT]');
const packageName = basename(fixture);
const packageUrl = new URL(encodeURIComponent(packageName), url).href;
const moduleUrl = new URL('pkg/voxy_web.js', url).href;
const browser = await projectBrowser(port);
const {errors, evaluate, waitFor} = browser;
try {
  await browser.open(url);
  await evaluate(`(async () => {
    const {WebEngine} = await import(${JSON.stringify(moduleUrl)});
    const create = WebEngine.create;
    const step = WebEngine.prototype.advance_project_frame;
    const render = WebEngine.prototype.render;
    window.testRecovery = {ticks:0, frames:0, failedAttempts:0, failNext:false};
    const t = window.testRecovery;
    WebEngine.create = function(...args) {
      // Device loss is reported asynchronously. Capture the checkpoint when
      // recovery starts, after the page has stopped scheduling frames.
      t.checkpoint ??= {
        state: t.last.project_game_state(), ticks: t.ticks, frames: t.frames,
      };
      if (t.failNext) {
        t.failNext = false;
        ++t.failedAttempts;
        return Promise.reject(new Error('injected adapter request failure'));
      }
      return create.apply(this,args);
    };
    WebEngine.prototype.advance_project_frame = function(elapsed) {
      if (t.last !== this && t.last) t.restored = this.project_game_state();
      t.last = this;
      const ticks = step.call(this, elapsed);
      t.ticks += ticks;
      return ticks;
    };
    WebEngine.prototype.render = function(...args) {
      const presented = render.apply(this,args);
      if (presented) ++t.frames;
      return presented;
    };
    return true;
  })()`);
  await browser.load(resolve(fixture));
  await waitFor("window.testRecovery.ticks >= 30");
  const before = await evaluate(`(() => {
    const t = window.testRecovery;
    t.canvas = document.querySelector('canvas');
    t.failNext = ${mode === 'retry'};
    const state = t.last.project_game_state();
    t.last.destroy_device_for_validation();
    return {state,ticks:t.ticks,frames:t.frames,backend:t.last.backend()};
  })()`);
  assert.equal(before.backend, 'BrowserWebGpu');
  await waitFor("window.testRecovery.checkpoint !== undefined");
  const checkpoint = await evaluate("window.testRecovery.checkpoint");
  assert.ok(checkpoint.ticks >= before.ticks);
  assert.ok(checkpoint.frames >= before.frames);
  let stopped = null;
  if (mode === 'retry') {
    await waitFor("document.querySelector('#recover').hidden === false");
    stopped = await evaluate(`(() => {
      const t = window.testRecovery;
      return {ticks:t.ticks,frames:t.frames,failedAttempts:t.failedAttempts,state:t.last.project_game_state()};
    })()`);
    assert.equal(stopped.failedAttempts,1);
    assert.equal(stopped.ticks,checkpoint.ticks);
    assert.equal(stopped.frames,checkpoint.frames);
    assert.equal(stopped.state,checkpoint.state);
    await evaluate("document.querySelector('#recover').click()");
  }
  await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(packageName)} && window.testRecovery.restored`);
  await waitFor(`window.testRecovery.ticks >= ${checkpoint.ticks + 30}`);
  const after = await evaluate(`(() => {
    const t = window.testRecovery;
    return {state:t.last.project_game_state(),restored:t.restored,ticks:t.ticks,frames:t.frames,
            newCanvas:t.canvas !== document.querySelector('canvas'),backend:t.last.backend()};
  })()`);
  assert.equal(after.restored,checkpoint.state);
  assert.notEqual(after.state,checkpoint.state);
  assert.ok(after.frames > checkpoint.frames);
  assert.equal(after.newCanvas,true);
  assert.equal(after.backend,'BrowserWebGpu');
  const control = await evaluate(`(async () => {
    const {WebEngine} = await import(${JSON.stringify(moduleUrl)});
    const engine = await WebEngine.create(document.createElement('canvas'), 'webgpu');
    const bytes = new Uint8Array(await (await fetch(${JSON.stringify(packageUrl)})).arrayBuffer());
    const stale = await engine.prepare_project_package(bytes);
    try {
      window.testRecovery.last.install_project_package(stale);
      throw new Error("installed a package from another GPU device");
    } catch (error) {
      if (!String(error).includes("different device")) throw error;
    }
    engine.load_project_package(bytes);
    let remaining = ${after.ticks};
    while (remaining > 0) {
      const batch = Math.min(remaining, 120);
      engine.step_project_game(batch);
      remaining -= batch;
    }
    return engine.project_game_state();
  })()`);
  assert.equal(after.state,control);
  assert.deepEqual(errors,[]);
  if (screenshot) await browser.capture(screenshot);
  for (const row of [before, checkpoint, stopped, after].filter(Boolean)) {
    row.state = JSON.parse(row.state);
    if (row.restored) row.restored = JSON.parse(row.restored);
  }
  console.log(JSON.stringify({mode,before,checkpoint,stopped,after,matchesUninterrupted:true},null,2));
} finally { await browser.close(); }
