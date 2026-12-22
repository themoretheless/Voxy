// Load a packaged static certified .vmodel project, run fixed ticks and capture
// the rendered canvas. Pixel-content checks run in tools/test_web_vmodel.py.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [port, url, fixture, statePath, screenshot, mode = 'static'] = process.argv.slice(2);
assert.ok(port && url && fixture && statePath && screenshot,
  'Usage: node project-vmodel.mjs CDP_PORT GAME_URL VMODEL_VPAK STATE_JSON SCREENSHOT [static|skinned|morph-lod]');
assert.ok(['static', 'skinned', 'morph-lod'].includes(mode), `unknown mode ${mode}`);
const packageName = basename(fixture);
const moduleUrl = new URL('pkg/voxy_web.js', url).href;
const browser = await projectBrowser(port);
const { errors, evaluate, waitFor } = browser;
try {
  await browser.open(url, `
    (() => {
      const frames = new Map();
      let next = 0;
      let time = 0;
      window.requestAnimationFrame = callback => { frames.set(++next, callback); return next; };
      window.cancelAnimationFrame = id => frames.delete(id);
      window.driveVmodelFrames = count => {
        for (let i = 0; i < count; i++) {
          time += 1000 / 60 + 0.00001;
          const ready = [...frames.values()];
          frames.clear();
          for (const frame of ready) frame(time);
        }
      };
    })();`);
  await evaluate(`(async () => {
    const {WebEngine} = await import(${JSON.stringify(moduleUrl)});
    const advance = WebEngine.prototype.advance_project_frame;
    window.testVmodel = {ticks: 0};
    WebEngine.prototype.advance_project_frame = function(elapsed) {
      const ticks = advance.call(this, elapsed);
      window.testVmodel.engine = this;
      window.testVmodel.ticks += ticks;
      return ticks;
    };
    return true;
  })()`);
  await browser.load(resolve(fixture));
  await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(packageName)}`
    + " || document.querySelector('#status').textContent.startsWith('Could not open')");
  const status = await evaluate("document.querySelector('#status').textContent");
  assert.equal(status, packageName, status);
  await evaluate('driveVmodelFrames(12)');
  const firstTicks = await evaluate('window.testVmodel.ticks');
  assert.ok(firstTicks > 0, 'no project ticks advanced');
  const backend = await evaluate('window.testVmodel.engine.backend()');
  const cameraTarget = await evaluate(
    'Array.from(window.testVmodel.engine.project_camera_target())');
  assert.deepEqual(cameraTarget, [0, 0, 0]);
  const state = JSON.parse(await evaluate('window.testVmodel.engine.project_game_state()'));
  const visibility = process.env.VOXY_TEST_VISIBILITY === '1'
    ? JSON.parse(await evaluate('window.testVmodel.engine.project_game_visibility()')) : null;
  const lod = state.lod;
  assert.ok(lod && Array.isArray(lod.instances), 'project state missing lod debug');
  const objectIds = state.objects.map(object => object.id);
  assert.ok(objectIds.includes('vmodel-near'));
  assert.ok(objectIds.includes('vmodel-far'));
  const models = state.objects
    .filter(object => object.id.startsWith('vmodel-'))
    .map(object => ({id: object.id, model: object.components['editor.model.v1']}))
    .sort((left, right) => left.id.localeCompare(right.id));
  assert.deepEqual(models, [
    {id: 'vmodel-far', model: 'mesh'},
    {id: 'vmodel-near', model: 'mesh'},
  ]);
  const canvas = await evaluate(`(() => {
    const element = document.querySelector('canvas');
    const r = element.getBoundingClientRect();
    return {
      x: r.x, y: r.y, width: r.width, height: r.height, scale: 1,
      backingWidth: element.width, backingHeight: element.height,
      devicePixelRatio: window.devicePixelRatio,
    };
  })()`);
  const captureData = await browser.capture(screenshot, {
    x: canvas.x, y: canvas.y, width: canvas.width, height: canvas.height, scale: 1,
  });
  let lodFirst = null;
  let posedCapture = null;
  let poseMoved = false;
  let posedTicks = firstTicks;
  if (mode !== 'static') {
    lodFirst = state.lod;
    await evaluate('driveVmodelFrames(24)');
    posedTicks = await evaluate('window.testVmodel.ticks');
    assert.ok(posedTicks > firstTicks, 'skinned pose did not advance ticks');
    await evaluate(`(() => {
      const element = document.querySelector('canvas');
      window.testVmodel.engine.render(0, element.width, element.height);
    })()`);
    const posedState = JSON.parse(await evaluate('window.testVmodel.engine.project_game_state()'));
    state.lod = posedState.lod;
    posedCapture = screenshot.replace(/\.png$/, '') + '-posed.png';
    const posedData = await browser.capture(posedCapture, {
      x: canvas.x, y: canvas.y, width: canvas.width, height: canvas.height, scale: 1,
    });
    poseMoved = captureData !== posedData;
  }
  assert.deepEqual(errors, []);
  // Exercise the actual wheel handler. Leave browser zoom shortcuts alone.
  if (visibility && mode === 'static') {
    visibility.zoom = await evaluate(`(() => {
      const element = document.querySelector('canvas');
      const engine = window.testVmodel.engine;
      element.focus();
      function scroll(deltaY, deltaMode = 1, ctrlKey = false) {
        const event = new WheelEvent('wheel', {deltaMode, deltaY, ctrlKey, cancelable: true});
        element.dispatchEvent(event);
        if (event.defaultPrevented === ctrlKey) throw Error('wheel routing');
      }
      function frame() {
        if (!engine.render(0, element.width, element.height)) throw Error('missed zoom frame');
        const visibility = JSON.parse(engine.project_game_visibility());
        const lod = JSON.parse(engine.project_game_state()).lod.instances;
        return {outside: visibility.view.outside, levels: Object.fromEntries(
          lod.map(row => [row.object, row.selected]))};
      }
      scroll(20, 1, true);
      const start = frame();
      scroll(20);
      scroll(600, 0);
      const far = frame();
      for (let i = 0; i < 35; i++) scroll(-40, 0);
      return [start, far, frame()];
    })()`);
    assert.deepEqual(errors, []);
  }
  // Widen the frustum without advancing animation. The newly visible
  // non-caster needs a first upload even when this tick was already drawn.
  if (visibility && mode !== 'static') {
    const sweep = await evaluate(`(() => {
      const engine = window.testVmodel.engine;
      const element = document.querySelector('canvas');
      const [w, h] = [element.width, element.height];
      function frame(width, height) {
        element.width = width;
        element.height = height;
        if (!engine.render(0, width, height)) throw Error("missed validation frame");
        return JSON.parse(engine.project_game_visibility());
      }
      return [frame(2048, 384), frame(2048, 384), frame(w, h)];
    })()`);
    visibility.resized = sweep;
    assert.deepEqual(errors, []);
  }
  writeFileSync(statePath, JSON.stringify({
    package: packageName,
    status,
    backend,
    ticks: posedTicks,
    firstTicks,
    cameraTarget,
    models,
    objectIds,
    lod: state.lod,
    ...(visibility && {visibility}),
    ...(mode !== 'static' ? {
      lodFirst,
      posedCapture: basename(posedCapture),
      poseMoved,
    } : {}),
    canvas: {
      backingWidth: canvas.backingWidth,
      backingHeight: canvas.backingHeight,
      cssWidth: canvas.width,
      cssHeight: canvas.height,
      devicePixelRatio: canvas.devicePixelRatio,
    },
    capture: basename(screenshot),
  }, null, 2) + '\n');
} finally {
  await browser.close();
}
