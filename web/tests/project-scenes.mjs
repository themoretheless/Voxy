// Walk through every scene of a package twice and compare the two laps: a
// scene seen before must look the same and upload no model again. What a
// revisit may still create are the uniforms and poses of its own objects.
// Each scene needs a button along its bottom edge that loads the next one.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [port, url, fixture, scenes, output, laps = '2', revisitBytes = '65536'] = process.argv.slice(2);
assert.ok(port && url && fixture && scenes && output,
  'Usage: node project-scenes.mjs CDP_PORT GAME_URL VPAK SCENE_COUNT OUTPUT_DIR [LAPS] [REVISIT_BYTES]');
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
      window.driveFrames = count => {
        for (let i = 0; i < count; i++) {
          time += 1000 / 60 + 0.00001;
          const ready = [...frames.values()];
          frames.clear();
          for (const frame of ready) frame(time);
        }
      };
      const work = window.gpuWork = {bufferBytes: 0, buffers: 0, textures: 0, pipelines: 0};
      function count(type, name, add) {
        const original = window[type]?.prototype[name];
        if (!original) return;
        window[type].prototype[name] = function(...args) {
          add(...args);
          return original.apply(this, args);
        };
      }
      count('GPUDevice', 'createBuffer', d => { work.buffers++; work.bufferBytes += d.size; });
      count('GPUDevice', 'createTexture', () => { work.textures++; });
      count('GPUDevice', 'createRenderPipeline', () => { work.pipelines++; });
      count('GPUDevice', 'createComputePipeline', () => { work.pipelines++; });
      count('WebGL2RenderingContext', 'createBuffer', () => { work.buffers++; });
      count('WebGL2RenderingContext', 'bufferData', (_, d) => {
        work.bufferBytes += typeof d === 'number' ? d : d?.byteLength ?? 0;
      });
      count('WebGL2RenderingContext', 'createTexture', () => { work.textures++; });
      count('WebGL2RenderingContext', 'linkProgram', () => { work.pipelines++; });
    })();`);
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
  await evaluate('driveFrames(2)');
  const visits = [];
  const total = Number(scenes) * Number(laps);
  for (let visit = 0; visit < total; visit++) {
    // The first lap starts with a switch too, so both laps see every scene
    // at the same tick after entering it.
    const switched = await evaluate(`(() => {
      const engine = window.testEngine;
      const canvas = document.querySelector('canvas');
      const before = {...window.gpuWork};
      const transitions = engine.project_scene_transitions();
      if (!engine.project_game_click(canvas.width / 2, canvas.height * 0.98)) throw Error('no button');
      const start = performance.now();
      engine.step_project_game(1);
      const milliseconds = performance.now() - start;
      if (engine.project_scene_transitions() !== transitions + 1) throw Error('no scene change');
      const work = Object.fromEntries(
        Object.entries(window.gpuWork).map(([key, value]) => [key, value - before[key]]));
      driveFrames(8);
      return {milliseconds, ...work, afterFrames: window.gpuWork.bufferBytes - before.bufferBytes};
    })()`);
    const canvas = await evaluate(`(() => {
      const r = document.querySelector('canvas').getBoundingClientRect();
      return {x: r.x, y: r.y, width: r.width, height: r.height, scale: 1};
    })()`);
    const file = join(output, `visit-${String(visit).padStart(2, '0')}.png`);
    const image = await browser.capture(file, canvas);
    const state = JSON.parse(await evaluate('window.testEngine.project_game_state()'));
    visits.push({...switched, lod: state.lod,
      sha256: createHash('sha256').update(image).digest('hex')});
  }
  const backend = await evaluate('window.testEngine.backend()');
  writeFileSync(join(output, 'visits.json'), JSON.stringify({backend, visits}, null, 2));
  assert.deepEqual(errors, []);
  for (const [index, visit] of visits.entries()) {
    const first = visits[index % Number(scenes)];
    assert.equal(visit.sha256, first.sha256, `visit ${index} looks different`);
    assert.deepEqual(visit.lod, first.lod, `visit ${index} selects other levels`);
    if (index >= Number(scenes)) {
      assert.ok(visit.afterFrames <= Number(revisitBytes),
        `visit ${index} created ${visit.afterFrames} buffer bytes`);
    }
  }
  console.log(JSON.stringify({backend, visits: visits.map(({lod, ...rest}) => rest)}, null, 2));
} finally { await browser.close(); }
