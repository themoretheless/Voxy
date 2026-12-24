// Switch the light of the first scene off while it runs. The frame must then
// match the next scene, which draws the same models and never had a light.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { basename, join, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [port, url, fixture, output] = process.argv.slice(2);
assert.ok(port && url && fixture && output,
  'Usage: node project-light.mjs CDP_PORT GAME_URL VPAK OUTPUT_DIR');
const packageName = basename(fixture);
const moduleUrl = new URL('pkg/voxy_web.js', url).href;
const browser = await projectBrowser(port);
const { errors, evaluate, waitFor } = browser;
try {
  await browser.open(url);
  await evaluate(`(async () => {
    const {WebEngine} = await import(${JSON.stringify(moduleUrl)});
    const advance = WebEngine.prototype.advance_project_frame;
    WebEngine.prototype.advance_project_frame = function(elapsed) {
      window.testEngine = this;
      return advance.call(this, elapsed);
    };
    return true;
  })()`);
  await browser.load(resolve(fixture));
  await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(packageName)}`
    + " || document.querySelector('#status').textContent.startsWith('Could not open')");
  const status = await evaluate("document.querySelector('#status').textContent");
  assert.equal(status, packageName, status);
  await waitFor('window.testEngine');
  // From here on only the test draws.
  await evaluate('(() => { window.requestAnimationFrame = () => 0; return true; })()');
  async function frame(name, press) {
    const canvas = await evaluate(`(() => {
      const engine = window.testEngine;
      const canvas = document.querySelector('canvas');
      const press = ${JSON.stringify(press ?? null)};
      if (press !== null) {
        if (!engine.project_game_click(canvas.width / 2, canvas.height * press)) throw Error('no button');
        engine.step_project_game(1);
      }
      if (!engine.render(0, canvas.width, canvas.height)) throw Error('nothing drawn');
      const r = canvas.getBoundingClientRect();
      // Leave out the buttons along both edges: a pressed one shows its focus.
      const edge = Math.ceil(r.height * 0.05);
      return {x: r.x, y: r.y + edge, width: r.width, height: r.height - 2 * edge, scale: 1};
    })()`);
    const image = await browser.capture(join(output, `light-${name}.png`), canvas);
    return createHash('sha256').update(image).digest('hex');
  }
  const lit = await frame('on');
  const off = await frame('off', 0.02);
  assert.equal(await evaluate('window.testEngine.project_scene_transitions()'), 0);
  const dark = await frame('never', 0.98);
  assert.equal(await evaluate('window.testEngine.project_scene_transitions()'), 1);
  assert.deepEqual(errors, []);
  assert.notEqual(off, lit, 'the light had no effect');
  assert.equal(off, dark, 'models keep the light that was switched off');
} finally { await browser.close(); }
