// Browser moving-audio E2E: drive a CharacterBody listener through real DOM
// key events and observe Doppler pitch, static occlusion, reverb-zone wet/dry
// and the front/back pinna cue through the wasm audio status binding.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [port, url, fixture, statePath] = process.argv.slice(2);
assert.ok(port && url && fixture && statePath,
  'Usage: node project-audio.mjs CDP_PORT|webkit|firefox GAME_URL AUDIO_VPAK STATE_JSON');
const moduleUrl = new URL('pkg/voxy_web.js', url).href;
const browser = await projectBrowser(port);
const { evaluate, waitFor, errors, key } = browser;
const phases = {};
const phaseAudio = {};
let totalTicks = 0;
try {
  await browser.open(url, `(() => {
    const raf = new Map();
    let next = 0, time = 0;
    window.requestAnimationFrame = fn => { raf.set(++next, fn); return next; };
    window.cancelAnimationFrame = id => raf.delete(id);
    window.driveAudio = count => {
      for (let i = 0; i < count; ++i) {
        const work = [...raf.values()];
        raf.clear();
        time += 1000 / 60 + .00001;
        for (const frame of work) frame(time);
        if (!/^(browser-audio\\.vpak|Could not open)/.test(
              document.querySelector('#status').textContent)) {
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
    canvas.style.width = '960px';
    canvas.style.height = '540px';
    window.rig = {
      steps: 0, audioFrames: 0, peak: 0, energy: 0,
      phaseStart: {frames: 0, energy: 0},
    };
    WebEngine.prototype.advance_project_frame = function(elapsed) {
      rig.engine = this;
      const steps = advance.call(this, elapsed);
      rig.steps += steps;
      return steps;
    };
    if (window.AudioBufferSourceNode) {
      const start = AudioBufferSourceNode.prototype.start;
      AudioBufferSourceNode.prototype.start = function(...args) {
        rig.audioFrames += this.buffer.length;
        const left = this.buffer.getChannelData(0), right = this.buffer.getChannelData(1);
        for (let i = 0; i < left.length; i++) {
          rig.peak = Math.max(rig.peak, Math.abs(left[i]), Math.abs(right[i]));
          rig.energy += left[i] * left[i] + right[i] * right[i];
        }
        this.disconnect();
        return start.call(this, ...args);
      };
    }
    return true;
  })()`);
  await browser.load(resolve(fixture));
  await waitFor(`/^(browser-audio\\.vpak|Could not open)/.test(document.querySelector('#status').textContent)`);
  assert.equal(await evaluate("document.querySelector('#status').textContent"), 'browser-audio.vpak');
  const audioButton = await evaluate(`(() => {
    const r = document.querySelector('#sound').getBoundingClientRect();
    return [r.x + r.width / 2, r.y + r.height / 2];
  })()`);
  await browser.click(...audioButton);
  await waitFor(`document.querySelector('#sound').getAttribute('aria-pressed') === 'true'`);
  await evaluate("document.querySelector('#game').focus()");
  // Baseline frame establishes the position baseline without advancing a tick.
  assert.equal(await evaluate('driveAudio(1)'), 0);
  const backend = await evaluate('rig.engine.backend()');
  assert.equal(backend, new URL(url).searchParams.get('backend') === 'webgl' ? 'Gl' : 'BrowserWebGpu');
  const status = () => evaluate('JSON.parse(rig.engine.project_game_audio_status())');
  const begin = async label => {
    await evaluate(`rig.phaseStart = {frames: rig.audioFrames, energy: rig.energy}`);
    phases[label] = await status();
  };
  const end = async label => {
    phases[label] = await status();
    phaseAudio[label] = await evaluate(`({
      frames: rig.audioFrames - rig.phaseStart.frames,
      energy: rig.energy - rig.phaseStart.energy,
    })`);
  };
  const advance = async (label, count) => {
    totalTicks += count;
    assert.equal(await evaluate(`driveAudio(${count})`), totalTicks);
    await end(label);
  };
  await begin('initial');
  await key('KeyW', 'w', 87, true);
  await begin('approach');
  await advance('approach', 30);
  await key('KeyW', 'w', 87, false);
  await key('KeyD', 'd', 68, true);
  await begin('clear');
  await advance('clear', 25);
  await key('KeyD', 'd', 68, false);
  const audio = await evaluate(`({
    frames: rig.audioFrames,
    peak: rig.peak,
    rms: Math.sqrt(rig.energy / (2 * rig.audioFrames)),
  })`);
  assert.equal(audio.frames, totalTicks * 800, 'lost or duplicated PCM frame');
  assert.ok(audio.frames > 0 && audio.peak > 0 && Number.isFinite(audio.peak), JSON.stringify(audio));
  assert.deepEqual(errors, []);
  writeFileSync(statePath, JSON.stringify({
    backend, fixture: 'browser-audio.vpak', ticks: totalTicks, audio,
    phaseAudio, phases,
  }, null, 2));
  console.log(JSON.stringify({ backend, ticks: totalTicks, audio }));
} finally {
  await browser.close();
}
