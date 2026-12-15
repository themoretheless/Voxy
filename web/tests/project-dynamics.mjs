import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [driver, url, fixture, screenshot] = process.argv.slice(2);
const moduleUrl = new URL('pkg/voxy_web.js', url).href;
const reference = JSON.parse(readFileSync(join(dirname(fixture), 'expected.json')));
assert.equal(reference.length, 64);
assert.equal(reference.at(-1).tick, 100);
const browser = await projectBrowser(driver);
const { evaluate, errors, waitFor } = browser;
try {
  await browser.open(url, `(() => {
    const frames = new Map();
    let next = 0, time = 0;
    window.requestAnimationFrame = cb => { frames.set(++next, cb); return next; };
    window.cancelAnimationFrame = id => frames.delete(id);
    window.drive = count => {
      for (let i = 0; i < count; ++i) {
        const ready = [...frames.values()];
        frames.clear();
        time += 1000 / 60 + .00001;
        for (const callback of ready) callback(time);
      }
      const scene = JSON.parse(testRig.engine.project_game_state());
      return {
        tick: testRig.tick,
        positions: Object.fromEntries(scene.objects.map(o => [o.id, o.translation.map(Math.fround)])),
      };
    };
  })()`);
  await evaluate(`(async () => {
    const { WebEngine } = await import(${JSON.stringify(moduleUrl)});
    const advance = WebEngine.prototype.advance_project_frame;
    window.testRig = { tick: 0 };
    WebEngine.prototype.advance_project_frame = function(elapsed) {
      const count = advance.call(this, elapsed);
      testRig.engine = this;
      testRig.tick += count;
      return count;
    };
    return true;
  })()`);
  await browser.load(resolve(fixture));
  await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(basename(fixture))}`);
  let at = -1;
  const poses = [];
  for (const sample of reference) {
    const row = await evaluate(`drive(${sample.tick - at})`);
    // JSON for a SceneDocument uses the shortest decimal representation of
    // each f32. Compare exact positions after decoding to the declared type.
    assert.deepEqual(row, sample, 'native and browser positions at tick ' + sample.tick);
    poses.push(row);
    at = sample.tick;
    if (at === 0) await browser.capture(join(dirname(screenshot), 'start.png'));
  }
  const backend = await evaluate('window.testRig.engine.backend()');
  const requested = new URL(url).searchParams.get('backend');
  if (requested === 'webgpu') assert.equal(backend, 'BrowserWebGpu');
  if (requested === 'webgl') assert.equal(backend, 'Gl');
  const original = await browser.capture(screenshot);
  assert.ok(!readFileSync(screenshot).equals(readFileSync(join(dirname(screenshot), 'start.png'))));
  // Import the same geometry in different units with a rotated up axis.
  // The package also replaces one OBJ with a textured glTF hierarchy.
  await browser.load(resolve(dirname(fixture), 'scaled.vpak'));
  await waitFor(`document.querySelector('#status').textContent === 'scaled.vpak'`);
  await evaluate('testRig.tick = 0');
  assert.deepEqual(await evaluate('drive(101)'), reference.at(-1));
  const scaled = await browser.capture(join(dirname(screenshot), 'scaled.png'));
  const pixels = await evaluate(`(async () => {
    async function rgba(encoded) {
      const blob = await (await fetch('data:image/png;base64,' + encoded)).blob();
      const image = await createImageBitmap(blob);
      const canvas = new OffscreenCanvas(image.width, image.height);
      const ctx = canvas.getContext('2d');
      ctx.drawImage(image, 0, 0);
      const bounds = document.querySelector('canvas').getBoundingClientRect();
      const top = Math.ceil(bounds.top * image.height / innerHeight);
      const data = ctx.getImageData(0, top, image.width, image.height - top).data;
      image.close();
      return data;
    }
    const a = await rgba(${JSON.stringify(original)});
    const b = await rgba(${JSON.stringify(scaled)});
    let changed = 0, pink = 0, green = 0, orange = 0, violet = 0;
    for (let i = 0; i < a.length; i += 4) {
      const r = a[i], g = a[i+1], v = a[i+2];
      if (r !== b[i] || g !== b[i+1] || v !== b[i+2] || a[i+3] !== b[i+3]) changed++;
      if (r > 210 && r > g+45 && v > g+12 && g > 100) pink++;
      if (g > 100 && g > r*1.6 && g > v) green++;
      if (r > 135 && r > g*1.35 && g > v*1.3) orange++;
      if (v > 135 && v > r*1.15 && r > g*1.18) violet++;
    }
    return {changed, pink, green, orange, violet};
  })()`);
  for (const color of ['pink', 'green', 'orange', 'violet']) {
    assert.ok(pixels[color] > 20, 'missing ' + color + ' material ' + JSON.stringify(pixels));
  }
  assert.equal(pixels.changed, 0, 'model settings changed the rendered assembly');
  assert.deepEqual(errors, []);
  console.log(JSON.stringify({backend, poses, pixels}));
} finally {
  await browser.close();
}
