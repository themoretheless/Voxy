// Replay the desktop input tape through the actual DOM and observe the Rust scene.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [driver, url, fixture, screenshot] = process.argv.slice(2);
const game = basename(dirname(fixture));
const reference = JSON.parse(readFileSync(join(dirname(fixture), 'player-package.json')));
const tape = JSON.parse(readFileSync(join(dirname(fixture), 'replay.json')));
const [width, height] = tape.viewport;
const browser = await projectBrowser(driver);
const { evaluate, waitFor, errors } = browser;
const moduleUrl = new URL('pkg/voxy_web.js', url).href;
try {
  await browser.open(url, `(() => {
    const raf = new Map();
    let next = 0, time = 0;
    window.requestAnimationFrame = fn => { raf.set(++next, fn); return next; };
    window.cancelAnimationFrame = id => raf.delete(id);
    window.driveReference = count => {
      for (let i = 0; i < count; ++i) {
        const work = [...raf.values()];
        raf.clear();
        time += 1000/60 + .00001;
        for (const frame of work) frame(time);
        if (document.querySelector('#status').textContent !== 'game.vpak') {
          throw Error(document.querySelector('#status').textContent);
        }
      }
      return rig.steps;
    };
  })()`);
  await evaluate(`(async () => {
    const {WebEngine} = await import(${JSON.stringify(moduleUrl)});
    const advance = WebEngine.prototype.advance_project_frame;
    const canvas = document.querySelector('#game');
    canvas.style.width = '${width}px';
    canvas.style.height = '${height}px';
    window.rig = {steps: 0, tape: new TextEncoder().encode(${JSON.stringify(JSON.stringify(tape))}),
      audioFrames: 0, peak: 0, energy:0};
    WebEngine.prototype.advance_project_frame = function(elapsed) {
      rig.engine = this;
      const steps = advance.call(this, elapsed);
      rig.steps += steps;
      return steps;
    };
    // Inspect the real samples on their way to WebAudio. Silence only the
    // test context, leaving system volume and mute state alone.
    if (window.AudioBufferSourceNode) {
      const start = AudioBufferSourceNode.prototype.start;
      AudioBufferSourceNode.prototype.start = function(...args) {
        rig.audioFrames += this.buffer.length;
        const left = this.buffer.getChannelData(0), right = this.buffer.getChannelData(1);
        for (let i = 0; i < left.length; i++) {
          rig.peak = Math.max(rig.peak, Math.abs(left[i]), Math.abs(right[i]));
          rig.energy += left[i]*left[i] + right[i]*right[i];
        }
        this.disconnect();
        return start.call(this, ...args);
      };
    }
    return true;
  })()`);
  await browser.load(resolve(fixture));
  await waitFor(`/^(game.vpak|Could not open)/.test(document.querySelector('#status').textContent)`);
  assert.equal(await evaluate("document.querySelector('#status').textContent"), 'game.vpak');
  const audioButton = await evaluate(`(() => {
    const r = document.querySelector('#sound').getBoundingClientRect();
    return [r.x + r.width/2, r.y + r.height/2];
  })()`);
  await browser.click(...audioButton);
  await waitFor(`document.querySelector('#sound').getAttribute('aria-pressed') === 'true'`);
  assert.equal(await evaluate('driveReference(1)'), 0);
  const backend = await evaluate('rig.engine.backend()');
  assert.equal(backend, new URL(url).searchParams.get('backend') === 'webgl' ? 'Gl' : 'BrowserWebGpu');
  const viewport = await evaluate(`(() => {
    const r = document.querySelector('#game').getBoundingClientRect();
    return {x:r.x, y:r.y, width:r.width, height:r.height, scale:1};
  })()`);
  assert.deepEqual([viewport.width, viewport.height], [width, height]);
  const positions = new Map(reference.replay.map(row => [row.step, row]));
  const timeline = [...new Set([0, ...positions.keys(), ...tape.events.map(e => e.tick), tape.ticks])].sort((a, b) => a-b);
  const samples = [];
  let previous = 0, scene, images = 0;
  for (const tick of timeline) {
    assert.equal(await evaluate('driveReference(' + (tick - previous) + ')'), tick);
    previous = tick;
    if (positions.has(tick)) {
      const row = await evaluate('JSON.parse(rig.engine.project_game_observation(rig.tape,' + tick + '))');
      samples.push(row);
      writeFileSync(join(dirname(screenshot), 'samples.json'), JSON.stringify(samples, null, 2));
      const expected = positions.get(tick);
      assert.deepEqual(row, expected, game + ' at tick ' + tick);
      const transitions = await evaluate('rig.engine.project_scene_transitions()');
      if (scene !== row.scene || transitions + 1 !== images) {
        assert.equal(transitions, images, "missed a scene load");
        await browser.capture(join(dirname(screenshot), 'scene-' + images++ + '.png'), viewport);
        scene = row.scene;
      }
    }
    for (const {action} of tape.events.filter(e => e.tick === tick)) {
      if ('click' in action) {
        const [x, y] = action.click;
        await browser.click(viewport.x + x, viewport.y + y);
      } else {
        const name = action.press ?? action.release;
        const key = name === 'Space' ? ' ' : name.length === 1 ? name.toLowerCase() : name;
        const code = name.length === 1 ? 'Key' + name : name;
        const virtual = {Enter:13, Tab:9, Space:32}[name] ?? name.charCodeAt(0);
        await browser.key(code, key, virtual, !!action.press);
      }
    }
  }
  await browser.capture(screenshot, viewport);
  assert.equal(images, reference.sceneTransitions + 1);
  assert.deepEqual(samples, reference.replay);
  const audio = await evaluate('({frames:rig.audioFrames,peak:rig.peak,rms:Math.sqrt(rig.energy / (2*rig.audioFrames))})');
  assert.equal(audio.frames, tape.ticks*800, 'lost or duplicated PCM frame');
  // The desktop host sums per tick, whereas this observation accumulates
  // every stereo pair in JS. Also allow the final f32 trig rounding of pan.
  assert.ok(Math.abs(audio.rms-reference.audioRms) <= 1e-7,
    'stereo energy differs ' + JSON.stringify({audio, native:reference.audioRms}));
  assert.ok(audio.frames > 0 && audio.peak > 0 && Number.isFinite(audio.peak), JSON.stringify(audio));
  assert.deepEqual(errors, []);
  console.log(JSON.stringify({game, backend, samples, transitions: images - 1, audio}));
} finally {
  await browser.close();
}
