// Same camera and tick, one controlled lighting change per package.
import assert from 'node:assert/strict';
import { dirname, join, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [driver, url, fixture, screenshot, mode] = process.argv.slice(2);
const browser = await projectBrowser(driver);
const { errors, evaluate, waitFor } = browser;
try {
  await browser.open(url, `(() => {
    const frames = new Map();
    let serial = 0, now = 0;
    window.requestAnimationFrame = cb => { frames.set(++serial, cb); return serial; };
    window.cancelAnimationFrame = id => frames.delete(id);
    window.renderFirstTick = () => {
      for (let i = 0; i < 2; i++) {
        const work = [...frames.values()];
        frames.clear();
        now += 1000/60 + .00001;
        for (const cb of work) cb(now);
      }
      return document.querySelector('#status').textContent;
    };
  })()`);
  const [width,height] = [960,540];
  const clip = await evaluate(`(() => {
    const canvas = document.querySelector('canvas');
    canvas.style.width = '${width}px';
    canvas.style.height = '${height}px';
    const r = canvas.getBoundingClientRect();
    return {x:r.left, y:r.top, width:r.width, height:r.height, scale:1};
  })()`);
  const backend = await evaluate("document.querySelector('#game').dataset.backend");
  const requested = new URL(url).searchParams.get("backend");
  assert.equal(backend, requested === 'webgpu' ? 'BrowserWebGpu' : 'Gl');
  async function capture(name) {
    const file = name + '.vpak';
    await browser.load(resolve(dirname(fixture), file));
    await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(file)}
        || document.querySelector('#status').textContent.startsWith('Could not open')`);
    assert.equal(await evaluate('renderFirstTick()'), file);
    return browser.capture(name === mode ? screenshot : join(dirname(screenshot), name+'.png'), clip);
  }

  async function compare(before, after) {
    return evaluate(`(async () => {
      async function rgba(encoded) {
        const blob = await (await fetch('data:image/png;base64,' + encoded)).blob();
        const image = await createImageBitmap(blob);
        const ctx = new OffscreenCanvas(image.width, image.height).getContext('2d');
        ctx.drawImage(image, 0, 0);
        const data = ctx.getImageData(0,0,image.width,image.height).data;
        image.close();
        return data;
      }
      const a = await rgba(${JSON.stringify(before)}), b = await rgba(${JSON.stringify(after)});
      let dark = 0, bright = 0, alpha = 0, max = 0, minX = ${width}, minY = ${height}, maxX = 0, maxY = 0;
      for (let i = 0; i < a.length; i += 4) {
        if (a[i+3] !== b[i+3]) alpha++;
        if (a[i] === b[i] && a[i+1] === b[i+1] && a[i+2] === b[i+2]) continue;
        const x = (i/4)%${width}, y = Math.floor(i/4/${width});
        minX = Math.min(x, minX); maxX = Math.max(x, maxX);
        minY = Math.min(y, minY); maxY = Math.max(y, maxY);
        const delta = a[i]+a[i+1]+a[i+2]-b[i]-b[i+1]-b[i+2];
        if (delta > 0) dark++; else bright++;
        max = Math.max(max, Math.abs(delta));
      }
      return {dark,bright,alpha,max,bounds:[minX,minY,maxX,maxY]};
    })()`);
  }
  if (mode === 'shadow') {
    const direct = await capture('direct');
    const shadow = await capture('shadow');
    const clear = await capture('uncast');
    const delta = await compare(direct, shadow);
    const neutral = await compare(direct, clear);
    assert.equal(neutral.dark + neutral.bright + neutral.alpha, 0, JSON.stringify(neutral));
    assert.ok(delta.dark > 100 && delta.max > 20, JSON.stringify(delta));
    assert.equal(delta.bright + delta.alpha, 0, JSON.stringify(delta));
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({backend, mode, delta, neutral}));
  } else {
    assert.equal(mode, 'fog');
    const vacuum = await capture('vacuum');
    const outside = await capture('outside');
    const absorb = await capture('absorb');
    const fog = await capture('fog');
    const neutral = await compare(vacuum, outside);
    const extinction = await compare(vacuum, absorb);
    const scattering = await compare(absorb, fog);
    assert.equal(neutral.dark + neutral.bright + neutral.alpha, 0, JSON.stringify(neutral));
    assert.ok(extinction.dark > 5000 && extinction.max > 30, JSON.stringify(extinction));
    assert.equal(extinction.bright + extinction.alpha, 0, JSON.stringify(extinction));
    assert.ok(scattering.bright > 5000 && scattering.max > 5, JSON.stringify(scattering));
    assert.equal(scattering.dark + scattering.alpha, 0, JSON.stringify(scattering));
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({backend, mode, extinction, scattering, neutral}));
  }
} finally {
  await browser.close();
}
