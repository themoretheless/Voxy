import assert from 'node:assert/strict';
import {gameSound} from '../game-sound.mjs';

const sources = [];
const ctx = {
  currentTime: 10,
  state: 'suspended',
  destination: {},
  resume() { this.state = 'running'; },
  suspend() { this.state = 'suspended'; },
  createBuffer(channels, n, rate) {
    assert.equal(channels, 2);
    assert.equal(rate, 48000);
    const stereo = [new Float32Array(n), new Float32Array(n)];
    return {duration:n/rate, getChannelData(index) { return stereo[index]; }};
  },
  createBufferSource() {
    const source = {
      connect(dest) { assert.equal(dest, ctx.destination); },
      disconnect() { this.disconnected = true; },
      start(time) { this.time = time; sources.push(this); },
      stop() { this.stopped = true; },
    };
    return source;
  },
};
let opens = 0;
const sound = gameSound(() => { opens++; return ctx; });
const block = new Float32Array(1600);
block.set([.25, -.25, .5, -.75]);
sound.submit(block);
assert.equal(opens, 0);
assert.equal(await sound.enable(true), true);
sound.submit(block);
sound.submit(block);
assert.equal(sources[0].time, 10.015);
assert.equal(sources[1].time, 10.015 + 1/60);
assert.deepEqual([...sources[0].buffer.getChannelData(0).slice(0,2)], [.25,.5]);
assert.deepEqual([...sources[0].buffer.getChannelData(1).slice(0,2)], [-.25,-.75]);
sources[0].onended();
assert.ok(sources[0].disconnected);
sound.clear();
assert.ok(!sources[0].stopped && sources[1].stopped && sources[1].disconnected);
assert.throws(() => sound.submit(new Float32Array(3)), /Invalid/);
assert.throws(() => sound.submit(new Float32Array(12802)), /Invalid/);
for (let i = 0; i < 250; ++i) {
  sound.submit(block);
  assert.ok(sources.at(-1).time + 1 / 60 <= ctx.currentTime + .18);
  assert.ok(sources.filter(s => !s.disconnected).length <= 12);
}
ctx.currentTime = 18;
sound.submit(new Float32Array(12800));
assert.equal(sources.at(-1).time, 18.015);
assert.equal(await sound.enable(false), false);
assert.ok(sources.every(s => s.disconnected));
const count = sources.length;
sound.submit(block);
assert.equal(sources.length, count);
await sound.enable(true);
assert.equal(opens, 1);
console.log('PCM channel order, focus changes, queue limits and device suspension passed');
