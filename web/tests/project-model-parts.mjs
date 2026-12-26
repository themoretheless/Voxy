// Load the model-parts fixture package, drive fixed ticks and capture the
// rendered canvas. Pixel/telemetry assertions run in tools/test_web_model_parts.py.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [port, url, fixture, statePath, screenshot] = process.argv.slice(2);
assert.ok(port && url && fixture && statePath && screenshot,
  'Usage: node project-model-parts.mjs CDP_PORT GAME_URL PARTS_VPAK STATE_JSON SCREENSHOT');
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
      window.drivePartFrames = count => {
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
    window.testParts = {ticks: 0};
    WebEngine.prototype.advance_project_frame = function(elapsed) {
      const ticks = advance.call(this, elapsed);
      window.testParts.engine = this;
      window.testParts.ticks += ticks;
      return ticks;
    };
    return true;
  })()`);
  await browser.load(resolve(fixture));
  await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(packageName)}`
    + " || document.querySelector('#status').textContent.startsWith('Could not open')");
  const status = await evaluate("document.querySelector('#status').textContent");
  assert.equal(status, packageName, status);
  await evaluate('drivePartFrames(12)');
  const ticks = await evaluate('window.testParts.ticks');
  assert.ok(ticks > 0, 'no project ticks advanced');
  const backend = await evaluate('window.testParts.engine.backend()');
  const cameraTarget = await evaluate(
    'Array.from(window.testParts.engine.project_camera_target())');
  assert.deepEqual(cameraTarget, [0, 0, 0]);
  const state = JSON.parse(await evaluate('window.testParts.engine.project_game_state()'));
  assert.ok(state.lod && Array.isArray(state.lod.instances), 'state missing lod telemetry');
  const objectIds = state.objects.map(object => object.id);
  const parts = state.objects
    .filter(object => object.components['editor.model-part.v1'] !== undefined)
    .map(object => ({
      id: object.id,
      model: object.components['editor.model.v1'],
      node: object.components['editor.model-part.v1'].node,
    }))
    .sort((left, right) => left.id.localeCompare(right.id));
  const wholeModels = state.objects
    .filter(object => object.components['editor.model.v1'] !== undefined
      && object.components['editor.model-part.v1'] === undefined)
    .map(object => ({id: object.id, model: object.components['editor.model.v1']}))
    .sort((left, right) => left.id.localeCompare(right.id));
  assert.deepEqual(parts.map(part => part.id), [
    'container-empty', 'hier-left', 'hier-right', 'hierarchy', 'part-direct', 'part-raw',
  ]);
  assert.deepEqual(wholeModels, [
    {id: 'whole-far', model: 'mesh'},
    {id: 'whole-near', model: 'mesh'},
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
  await browser.capture(screenshot, {
    x: canvas.x, y: canvas.y, width: canvas.width, height: canvas.height, scale: 1,
  });
  assert.deepEqual(errors, []);
  writeFileSync(statePath, JSON.stringify({
    package: packageName,
    status,
    backend,
    ticks,
    cameraTarget,
    objectIds,
    parts,
    wholeModels,
    lod: state.lod,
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
