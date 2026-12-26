// Browser terrain-world audio E2E: `web/index.html?voxel=1` owns a real
// 27-chunk voxy_world::World; the listener follows the CharacterBody and three
// spatial sources sit above (clear), below (terrain-occluded) and rear-right-
// above the listener. Audio is extracted through the external-world cached path.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { connect } from './project-driver.mjs';

const [port, url, statePath] = process.argv.slice(2);
assert.ok(port && url && statePath, 'Usage: node terrain-audio.mjs CDP_PORT URL STATE_JSON');
const { send, evaluate, waitFor, errors } = await connect(port);
const phases = {};

async function click(selector) {
  const [x, y] = await evaluate(`(() => {
    const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  })()`);
  await send('Input.dispatchMouseEvent', {
    type: 'mousePressed', x, y, button: 'left', clickCount: 1, buttons: 1,
  });
  await send('Input.dispatchMouseEvent', {
    type: 'mouseReleased', x, y, button: 'left', clickCount: 1, buttons: 0,
  });
}
async function key(code, key, virtual, pressed) {
  await send('Input.dispatchKeyEvent', {
    type: pressed ? 'rawKeyDown' : 'keyUp', code, key, windowsVirtualKeyCode: virtual,
  });
}
async function drive(frames) {
  for (let i = 0; i < frames; i++) {
    await evaluate('driveTerrain(1)');
  }
}
async function driveUntilAudioStep(previousSteps, maxFrames = 120) {
  for (let i = 0; i < maxFrames; i++) {
    await evaluate('driveTerrain(1)');
    const steps = Number(await evaluate(
      "Number(document.querySelector('#scene').dataset.audioSteps || 0)"));
    if (steps > previousSteps) return steps;
  }
  const info = await evaluate(`(() => {
    const c = document.querySelector('#scene');
    return {status: document.querySelector('#status').textContent, error: window.voxyDemo.error,
      ticks: c.dataset.characterTicks, audioSteps: c.dataset.audioSteps,
      pos: c.dataset.characterPosition, paused: c.dataset.paused,
      destroyed: c.dataset.destroyedBlocks, water: c.dataset.waterSettled,
      waterError: c.dataset.waterError};
  })()`);
  throw Error('audio step did not advance after ' + maxFrames + ' frames: ' + JSON.stringify(info));
}
const status = () => evaluate('JSON.parse(window.voxyDemo.audioStatus())');
const captureAudio = () => evaluate(`({
  frames: terrainAudioRig.audioFrames,
  peak: terrainAudioRig.peak,
  rms: Math.sqrt(terrainAudioRig.energy / (2 * terrainAudioRig.audioFrames)),
})`);
try {
  await send('Runtime.enable');
  await send('Page.enable');
  await send('Page.addScriptToEvaluateOnNewDocument', { source: `(() => {
    const raf = new Map();
    let next = 0, time = 0;
    window.requestAnimationFrame = fn => { raf.set(++next, fn); return next; };
    window.cancelAnimationFrame = id => raf.delete(id);
    window.terrainAudioRig = {audioFrames: 0, peak: 0, energy: 0, drives: 0};
    window.driveTerrain = count => {
      for (let i = 0; i < count; i++) {
        const work = [...raf.values()];
        raf.clear();
        time += 1000 / 60 + .00001;
        for (const fn of work) fn(time);
        window.terrainAudioRig.drives++;
        const failure = window.voxyDemo?.error;
        if (failure) throw Error(failure);
      }
      return Number(document.querySelector('#scene').dataset.characterTicks || 0);
    };
    if (window.AudioBufferSourceNode) {
      const start = AudioBufferSourceNode.prototype.start;
      AudioBufferSourceNode.prototype.start = function(...args) {
        terrainAudioRig.audioFrames += this.buffer.length;
        const left = this.buffer.getChannelData(0), right = this.buffer.getChannelData(1);
        for (let i = 0; i < left.length; i++) {
          terrainAudioRig.peak = Math.max(terrainAudioRig.peak, Math.abs(left[i]), Math.abs(right[i]));
          terrainAudioRig.energy += left[i] * left[i] + right[i] * right[i];
        }
        this.disconnect();
        return start.call(this, ...args);
      };
    }
  })();` });
  await send('Page.navigate', { url });
  await waitFor(`window.voxyDemo && (window.voxyDemo.voxelQuads || window.voxyDemo.error)`);
  assert.equal(await evaluate('window.voxyDemo.error'), null, await evaluate('document.querySelector("#status").textContent'));
  assert.ok(Number(await evaluate('window.voxyDemo.voxelQuads')) > 0, 'voxel terrain did not load');
  await waitFor(`window.AudioContext && !document.querySelector('#sound').hidden`);
  await click('#sound');
  await waitFor(`document.querySelector('#sound').getAttribute('aria-pressed') === 'true'`);
  const backend = await evaluate('window.voxyDemo.backend');
  // Let the character fall from spawn onto the terrain and settle.
  let ticks = 0;
  for (let attempt = 0; attempt < 1800 && ticks < 130; attempt++) {
    ticks = await evaluate('driveTerrain(1)');
  }
  assert.ok(ticks >= 60, 'character did not advance enough ticks: ' + ticks);
  assert.ok(ticks >= 120, 'character did not reach settled tick budget: ' + ticks);
  // Extra idle frames: audio/caching must settle into reuse without new builds.
  phases.settled = await status();
  const settledFrames = (await captureAudio()).frames;
  await drive(20);
  phases.idle = await status();
  const idleAudio = await captureAudio();
  assert.ok(idleAudio.frames > settledFrames, 'idle audio did not advance');
  // Move the listener with a real DOM key; sources follow and cache rebuilds.
  const settledX = phases.idle.listenerLocal[0];
  await key('KeyD', 'd', 68, true);
  let moved = false;
  for (let i = 0; i < 600 && !moved; i++) {
    await evaluate('driveTerrain(1)');
    const x = await evaluate(`(() => {
      const c = document.querySelector('#scene');
      const p = (c.dataset.characterPosition || '').split(',').map(Number);
      return p.length === 3 && Number.isFinite(p[0]) ? p[0] : null;
    })()`);
    if (x !== null && Math.abs(x - settledX) > 0.02) moved = true;
  }
  await key('KeyD', 'd', 68, false);
  await drive(2);
  assert.ok(moved, 'D did not move the character/listener');
  phases.moved = await status();
  // Terrain edit: destroy the center blocks (world revision bump + cache
  // invalidation); the occluded-below path loses solids near the surface.
  await click('#destroy');
  await driveUntilAudioStep(phases.moved.steps);
  await drive(1);
  phases.edited = await status();
  const destroyed = Number(await evaluate("document.querySelector('#scene').dataset.destroyedBlocks || 0"));
  assert.ok(destroyed > 0, 'destroy edit did not change blocks');
  const audio = await captureAudio();
  assert.equal(audio.frames, phases.edited.frames, 'captured PCM frames differ from rendered frames');
  assert.ok(audio.frames > 0 && audio.peak > 0 && Number.isFinite(audio.peak), JSON.stringify(audio));
  assert.deepEqual(errors, []);
  writeFileSync(statePath, JSON.stringify({
    backend, ticks, destroyed, audio, phases,
  }, null, 2));
  console.log(JSON.stringify({ backend, ticks, destroyed, audio, cache: phases.idle.cache }));
} finally {
  await send('Browser.close').catch(() => {});
}
