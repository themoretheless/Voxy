import assert from 'node:assert/strict';
import {gameClock} from '../game-clock.mjs';

let now = 0, id = 0;
const frames = new Map();
const timers = new Map();
const host = {
  performance: {now: () => now},
  document: {hidden: false},
  requestAnimationFrame(cb) { frames.set(++id, cb); return id; },
  cancelAnimationFrame(n) { frames.delete(n); },
  setTimeout(cb, wait) { timers.set(++id, {cb, wait}); return id; },
  clearTimeout(n) { timers.delete(n); },
};
function one(map) {
  assert.equal(map.size, 1);
  const [id, value] = map.entries().next().value;
  map.delete(id);
  return value;
}
function tick() {
  const {cb, wait} = one(timers);
  now += wait;
  cb();
}
function present() {
  now += 8;
  one(frames)(now);
}

let lost = false, recovering = 0, more = true;
const draws = [];
const clock = gameClock({
  advance(time) { draws.push(time); return more; },
  lost: () => lost,
  recover() { recovering++; },
}, host);
clock.start();
present();
tick(); // A slow frame by itself must never advance simulation on a timer.
assert.deepEqual(draws, [8]);
lost = true;
host.document.hidden = true;
tick();
assert.equal(recovering, 0);
host.document.hidden = false;
const staleFrame = frames.values().next().value;
tick();
assert.equal(recovering, 1);
assert.equal(frames.size + timers.size, 0); // Wait for the user after a failed retry.
lost = false;
clock.start(true);
staleFrame(now);
assert.equal(draws.length, 1);
tick();
tick();
assert.equal(draws.length, 3);
assert.equal(frames.size, 1);
host.document.hidden = true;
tick();
assert.equal(draws.length, 3);
host.document.hidden = false;
tick();
assert.equal(draws.length, 4);
present();
assert.equal(draws.length, 5);
present();
tick();
assert.equal(draws.length, 6);
const staleTimer = timers.values().next().value;
clock.start();
staleTimer.cb();
assert.equal(timers.size, 1);
more = false;
present();
assert.equal(frames.size + timers.size, 0);
clock.start(true);
tick();
assert.equal(frames.size + timers.size, 0);
console.log('Device loss, paused animation callbacks, clock handoff and hidden tabs passed');
