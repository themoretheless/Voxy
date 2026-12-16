// Web decal limit/fallback/recovery scenario: load an over-count package and
// an over-byte-budget package (both must fail cleanly), then load the valid
// basic and exit packages to prove recovery and per-package texture replacement.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [port, url, overFixture, byteFixture, basicFixture, exitFixture, statePath,
  basicPath, exitPath] = process.argv.slice(2);
assert.ok(port && url && overFixture && byteFixture && basicFixture && exitFixture
  && statePath && basicPath && exitPath,
  'Usage: node project-decals-limits.mjs CDP_PORT GAME_URL OVER_VPAK BYTE_VPAK BASIC_VPAK EXIT_VPAK STATE_JSON BASIC_PNG EXIT_PNG');
const overName = basename(overFixture);
const byteName = basename(byteFixture);
const basicName = basename(basicFixture);
const exitName = basename(exitFixture);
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
  const status = () => evaluate("document.querySelector('#status').textContent");
  const ticks = () => evaluate('window.testDecals.ticks');
  const state = () => evaluate('window.testDecals.engine.project_game_state()').then(JSON.parse);
  const clip = () => evaluate(`(() => {
    const element = document.querySelector('canvas');
    const r = element.getBoundingClientRect();
    return { x: r.x, y: r.y, width: r.width, height: r.height, scale: 1 };
  })()`);
  const waitFailure = async (name, expected) => {
    await waitFor(`(() => {
      const text = document.querySelector('#status').textContent;
      return text.startsWith(${JSON.stringify('Could not open ' + name + '.')})
        && text.includes(${JSON.stringify(expected)});
    })()`);
    return status();
  };
  const driveToTick = async target => {
    for (let attempt = 0; attempt < 10 && (await ticks()) < target; attempt++) {
      await evaluate('driveDecalFrames(1)');
    }
    assert.ok((await ticks()) >= target, `ticks did not reach ${target}`);
    return ticks();
  };

  // 65 distinct logical keys exceed MAX_DECAL_TEXTURES = 64.
  await browser.load(resolve(overFixture));
  const countStatus = await waitFailure(overName, 'decal texture count budget exceeded');
  // Two 4096x2048 textures exceed the 64 MiB mip-chain budget after the first upload.
  await browser.load(resolve(byteFixture));
  const byteStatus = await waitFailure(byteName, 'decal texture byte budget exceeded');

  // The failed load leaves no stale scene; a valid package loads and renders.
  const basicStart = await ticks();
  await browser.load(resolve(basicFixture));
  await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(basicName)}`);
  const basicTicks = await driveToTick(basicStart + 1);
  const basicState = await state();
  assert.ok(basicState.objects.some(object => object.id === 'burn'));
  assert.ok(basicState.objects.some(object => object.id === 'trigger'));
  assert.equal(basicState.objects.filter(object => object.id.startsWith('runtime-decal-')).length, 1);
  const basicClip = await clip();
  await browser.capture(basicPath, basicClip);

  // Loading a different package rebuilds the decal texture table and scene.
  const exitStart = await ticks();
  await browser.load(resolve(exitFixture));
  await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(exitName)}`);
  const exitTicks = await driveToTick(exitStart + 1);
  const exitState = await state();
  assert.ok(exitState.objects.some(object => object.id === 'exit-keep-trigger'));
  assert.ok(!exitState.objects.some(object => object.id === 'burn'));
  assert.equal(exitState.objects.filter(object => object.id.startsWith('runtime-decal-')).length, 4);
  assert.equal(exitState.objects.find(object => object.id === 'exit-keep-collider').active, false);
  const exitClip = await clip();
  await browser.capture(exitPath, exitClip);
  assert.deepEqual(errors, []);
  writeFileSync(statePath, JSON.stringify({
    statuses: {
      count: { file: overName, text: countStatus },
      byte: { file: byteName, text: byteStatus },
      basic: basicName,
      exit: exitName,
    },
    backend: await evaluate('window.testDecals.engine.backend()'),
    ticks: { basic: basicTicks, exit: exitTicks },
    basicRuntime: basicState.objects
      .filter(object => object.id.startsWith('runtime-decal-'))
      .map(object => ({ id: object.id, texture: object.components['game.decal-3d.v1'].texture ?? null })),
    exitRuntime: exitState.objects
      .filter(object => object.id.startsWith('runtime-decal-'))
      .map(object => ({
        id: object.id,
        texture: object.components['game.decal-3d.v1'].texture ?? null,
        lifetime: object.components['game.decal-3d.v1'].lifetime ?? null,
      })),
    captures: { basic: basename(basicPath), exit: basename(exitPath) },
  }));
} finally {
  await browser.close();
}
