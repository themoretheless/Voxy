// River Run through a touch direction pad and simultaneous in-game buttons.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {projectBrowser} from './project-browser.mjs';

const [driver, url, fixture, screenshot] = process.argv.slice(2);
const read = name => JSON.parse(readFileSync(join(dirname(fixture), name)));
const expected = read('player-package.json').replay;
const tape = read('replay.json');
const browser = await projectBrowser(driver, true);
const {evaluate, waitFor} = browser;
const touches = new Map();
const out = name => join(dirname(screenshot), name + '.png');
const presses = async (id, point) => {
  if (point) {
    touches.set(id, {id, ...point});
    await browser.touch('touchStart', [...touches.values()]);
  } else {
    await browser.touch('touchEnd', [touches.get(id)]);
    touches.delete(id);
  }
};
const measure = () => evaluate(`(() => {
  const box = element => {
    const {x, y, width, height} = element.getBoundingClientRect();
    return {x, y, width, height};
  };
  const buttons = [...document.querySelectorAll('#touch-controls button')].map(box);
  return {canvas:box(document.querySelector('#game')), buttons, width:innerWidth, height:innerHeight};
})()`);
const layout = async () => {
  const screen = await measure();
  const c = screen.canvas;
  assert.ok(c.width > 0 && c.height > 0, JSON.stringify(screen));
  assert.equal(screen.buttons.length, 5);
  for (const b of screen.buttons) {
    assert.ok(b.width >= 44 && b.height >= 44 && b.x >= 0 && b.y >= c.y+c.height
      && b.x+b.width <= screen.width && b.y+b.height <= screen.height, JSON.stringify(screen));
  }
  return screen;
};
try {
  await browser.open(url, `(() => {
    const work = new Map();
    let serial = 0, now = 0;
    window.requestAnimationFrame = frame => { work.set(++serial,frame); return serial; };
    window.cancelAnimationFrame = id => work.delete(id);
    window.playTouch = times => {
      for (let i = 0; i < times; ++i) {
        const frames = [...work.values()];
        work.clear();
        now += 1000/60 + .00001;
        for (const frame of frames) frame(now);
      }
      return window.touchTest.ticks;
    };
  })()`);
  await evaluate(`(async () => {
    const {WebEngine} = await import('./pkg/voxy_web.js');
    const advance = WebEngine.prototype.advance_project_frame;
    window.touchTest = {ticks:0, tape:new TextEncoder().encode(${JSON.stringify(JSON.stringify(tape))})};
    WebEngine.prototype.advance_project_frame = function(dt) {
      touchTest.game = this;
      const n = advance.call(this,dt);
      touchTest.ticks += n;
      return n;
    };
    const click = WebEngine.prototype.project_game_click;
    touchTest.clicks = [];
    WebEngine.prototype.project_game_click = function(x, y) {
      touchTest.clicks.push([x, y]);
      return click.call(this,x,y);
    };
    window.paint = () => {
      const canvas = document.querySelector('#game');
      touchTest.game.render(0, Math.round(canvas.clientWidth*devicePixelRatio),
        Math.round(canvas.clientHeight*devicePixelRatio));
    };
  })()`);
  await browser.load(resolve(fixture));
  await waitFor("document.querySelector('#status').textContent === 'game.vpak'");
  assert.equal(await evaluate('playTouch(1)'), 0);
  const portrait = await layout();
  assert.ok(portrait.width < portrait.height);
  const backend = await evaluate('touchTest.game.backend()');
  assert.equal(backend, new URL(url).searchParams.get('backend') === 'webgl' ? 'Gl' : 'BrowserWebGpu');
  const image = await browser.capture(screenshot);
  await evaluate('touchTest.game.set_project_touch_buttons(false);paint()');
  const keyboard = await browser.capture(out('keyboard'));
  assert.ok(keyboard !== image, 'touch and keyboard legends must differ');
  await evaluate('touchTest.game.set_project_touch_buttons(true);paint()');
  assert.ok(await browser.capture(out('touch')) === image, 'restoring the touch legend changed the image');
  const origin = {id:7, x:portrait.canvas.width/2, y:portrait.canvas.y+40};
  const away = {...origin, x:origin.x+40};
  await browser.touch('touchStart', [origin]);
  await browser.touch('touchCancel', []);
  await browser.touch('touchStart', [origin]);
  await browser.touch('touchMove', [away]);
  await browser.touch('touchMove', [origin]);
  await browser.touch('touchEnd', [origin]);
  await browser.touch('touchStart', [origin]);
  await evaluate("document.querySelector('#sound').focus()");
  await browser.touch('touchEnd', [origin]);
  await evaluate("document.querySelector('#game').focus()");
  assert.deepEqual(await evaluate('touchTest.clicks'), [], 'cancelled taps must not activate');
  let clicks = 0;
  const samples = [];
  const points = new Map(expected.map(row => [row.step, row]));
  let screen = portrait, previous = 0;
  const ticks = [...new Set([...points.keys(), ...tape.events.map(e => e.tick)])].sort((a,b) => a-b);
  for (const tick of ticks) {
    assert.equal(await evaluate('playTouch('+(tick-previous)+')'), tick);
    previous = tick;
    if (points.has(tick)) {
      const row = await evaluate('JSON.parse(touchTest.game.project_game_observation(touchTest.tape,'+tick+'))');
      assert.deepEqual(row, points.get(tick), 'touch replay at tick '+tick);
      samples.push(row);
    }
    for (const {action} of tape.events.filter(e => e.tick === tick)) {
      if ('click' in action) {
        const r = screen.canvas;
        const [x,y] = action.click.map((v,i) => v/tape.viewport[i]);
        await presses(2, {x:r.x+x*r.width, y:r.y+y*r.height});
        await presses(2, null);
        assert.equal(await evaluate('touchTest.clicks.length'), ++clicks, 'one activation per tap');
      } else {
        assert.equal(action.press ?? action.release, 'W');
        const w = screen.buttons[0];
        await presses(1, action.press ? {x:w.x+w.width/2,y:w.y+w.height/2} : null);
        if ('release' in action) {
          await browser.resizeTouch(820,420);
          await waitFor('innerWidth > innerHeight');
          await evaluate('paint()');
          screen = await layout();
          await browser.capture(out('landscape'));
        }
      }
    }
  }
  assert.deepEqual(samples, expected);
  assert.ok(screen.width > screen.height);
  assert.equal(touches.size,0);
  // The last tap resets the level. Keep the live WebAssembly instance
  // through the two floor seams, the wall corner and the final rail.
  const extension = {...tape, ticks:1800, watch:['breach-projectile'],
    samples:[422,423,424,573,723,1572,1573,1574,1800]};
  const reset = tape.events.at(-1).tick + 1;
  assert.equal(reset, 169);
  await evaluate('touchTest.longTape = new TextEncoder().encode(' +
    JSON.stringify(JSON.stringify(extension)) + '); true');
  const endurance = [];
  for (const tick of extension.samples) {
    while (previous < tick) {
      const n = Math.min(30, tick - previous);
      assert.equal(await evaluate('playTouch(' + n + ')'), previous + n);
      previous += n;
    }
    const row = await evaluate('JSON.parse(touchTest.game.project_game_observation(touchTest.longTape,'+tick+'))');
    assert.equal(row.tick, tick);
    const cube = row.watch['breach-projectile'];
    assert.ok(cube?.active);
    assert.deepEqual(cube.rotation, [0,0,0,1]);
    const [x,y,z] = cube.translation;
    assert.deepEqual([y,z], [0.25,1.25]);
    const goal = Math.min(-2.1+(tick-reset)*0.2/60, 2.58);
    assert.ok(Math.abs(x-goal) < 3e-7, 'incorrect slide at ' + tick);
    endurance.push(row);
  }
  assert.equal(endurance.at(-1).scene_blake3, endurance.at(-3).scene_blake3);
  assert.equal(await evaluate('touchTest.clicks.length'), clicks);
  assert.deepEqual(browser.errors,[]);
  await browser.capture(out('rest'));
  console.log(JSON.stringify({backend, portrait, landscape:screen, clicks, samples, endurance}));
} finally {
  await browser.close();
}

