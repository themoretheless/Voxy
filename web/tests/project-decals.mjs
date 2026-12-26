// Load a packaged decal fixture, advance fixed ticks and capture textured,
// fallback and trigger-spawned decals for pixel checks in tools/test_web_decals.py.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [port, url, fixture, statePath, initialPath, latePath] = process.argv.slice(2);
assert.ok(port && url && fixture && statePath && initialPath && latePath,
  'Usage: node project-decals.mjs CDP_PORT GAME_URL DECALS_VPAK STATE_JSON INITIAL_PNG LATE_PNG');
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
      window.driveDecalFrames = count => {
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
    window.testDecals = {ticks: 0, engine: null};
    WebEngine.prototype.advance_project_frame = function(elapsed) {
      const ticks = advance.call(this, elapsed);
      window.testDecals.engine = this;
      window.testDecals.ticks += ticks;
      return ticks;
    };
    return true;
  })()`);
  await browser.load(resolve(fixture));
  await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(packageName)}`
    + " || document.querySelector('#status').textContent.startsWith('Could not open')");
  const status = await evaluate("document.querySelector('#status').textContent");
  assert.equal(status, packageName, status);
  const canvas = await evaluate(`(() => {
    const element = document.querySelector('canvas');
    const r = element.getBoundingClientRect();
    return {
      x: r.x, y: r.y, width: r.width, height: r.height, scale: 1,
      backingWidth: element.width, backingHeight: element.height,
    };
  })()`);
  await evaluate('driveDecalFrames(4)');
  const initialTicks = await evaluate('window.testDecals.ticks');
  assert.ok(initialTicks > 0, 'no project ticks advanced');
  const initialState = JSON.parse(await evaluate('window.testDecals.engine.project_game_state()'));
  const runtime = initialState.objects.filter(object => object.id.startsWith('runtime-decal-'));
  assert.equal(runtime.length, 1, `expected one trigger-spawned decal, got ${JSON.stringify(runtime)}`);
  assert.equal(runtime[0].components['game.decal-3d.v1'].texture, 'decal-trigger');
  const trigger = initialState.objects.find(object => object.id === 'trigger');
  assert.equal(trigger.components['game.trigger-decal-3d.v1'].despawn_on_exit, true);
  assert.equal(trigger.components['game.trigger-decal-3d.v1'].decal.texture, 'decal-trigger');
  const authored = initialState.objects
    .filter(object => object.components['game.decal-3d.v1'])
    .filter(object => !object.id.startsWith('runtime-decal-'))
    .map(object => ({
      id: object.id,
      texture: object.components['game.decal-3d.v1'].texture ?? null,
      lifetime: object.components['game.decal-3d.v1'].lifetime ?? null,
    }))
    .sort((left, right) => left.id.localeCompare(right.id));
  for (const expected of [
    {id: 'burn', texture: 'decal-burn', lifetime: null},
    {id: 'soot', texture: 'decal-soot', lifetime: null},
    {id: 'untextured', texture: null, lifetime: null},
    {id: 'missing', texture: 'decal-missing', lifetime: null},
    {id: 'broken', texture: 'decal-broken', lifetime: null},
  ]) {
    assert.deepEqual(authored.find(item => item.id === expected.id), expected);
  }
  const backend = await evaluate('window.testDecals.engine.backend()');
  await browser.capture(initialPath, {
    x: canvas.x, y: canvas.y, width: canvas.width, height: canvas.height, scale: 1,
  });
  await evaluate('driveDecalFrames(60)');
  const lateTicks = await evaluate('window.testDecals.ticks');
  assert.ok(lateTicks > initialTicks, 'decal expiry ticks did not advance');
  const lateState = JSON.parse(await evaluate('window.testDecals.engine.project_game_state()'));
  assert.ok(
    lateState.objects.some(object => object.id === runtime[0].id),
    'expired trigger decal node must stay present while suppressed'
  );
  await browser.capture(latePath, {
    x: canvas.x, y: canvas.y, width: canvas.width, height: canvas.height, scale: 1,
  });
  assert.deepEqual(errors, []);
  writeFileSync(statePath, JSON.stringify({
    package: packageName,
    status,
    backend,
    ticks: lateTicks,
    firstTicks: initialTicks,
    canvas,
    authored,
    runtime: runtime.map(object => ({
      id: object.id,
      texture: object.components['game.decal-3d.v1'].texture ?? null,
      lifetime: object.components['game.decal-3d.v1'].lifetime ?? null,
    })),
    initialCapture: basename(initialPath),
    lateCapture: basename(latePath),
  }));
} finally {
  await browser.close();
}
