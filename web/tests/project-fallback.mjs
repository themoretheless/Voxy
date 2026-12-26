import {createRequire} from 'node:module';
import assert from 'node:assert/strict';
import {resolve} from 'node:path';

const [driver, url, file, capture] = process.argv.slice(2);
assert.ok(['webkit', 'firefox'].includes(driver) && file && capture);
assert.equal(new URL(url).hostname, '127.0.0.1');
const pw = createRequire(import.meta.url)('playwright-core');
const browser = await pw[driver].launch({headless: true});
try {
  const page = await browser.newPage({viewport: {width: 880, height: 540}});
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  // Exercise absence of the API even on hosts where the adapter works.
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'gpu', {value: undefined});
  });
  await page.goto(url + '?test=1&backend=webgpu#play');
  await page.waitForSelector('#fallback');
  assert.equal(await page.isDisabled('#package'), true);
  assert.equal(await page.getAttribute('#game', 'data-backend'), null);
  assert.match(await page.textContent('#status'), /WebGPU is unavailable/);
  const target = url + '?test=1&backend=webgl#play';
  assert.equal(await page.getAttribute('#fallback', 'href'), target);
  await page.screenshot({path: capture});
  await page.click('#fallback');
  await page.waitForURL(target);
  await page.waitForSelector('#package:enabled', {state: 'attached'});
  assert.equal(await page.getAttribute('#game', 'data-backend'), 'Gl');
  assert.equal(await page.isHidden('#fallback'), true);
  await page.setInputFiles('#package', resolve(file));
  await page.waitForSelector('#game:focus');
  assert.equal(await page.textContent('#status'), 'walk.vpak');
  assert.deepEqual(errors, []);
  console.log(JSON.stringify({browser:driver, version:browser.version(),
    webgpuUnavailable:true, explicitlySelected:'Gl', game:'walk.vpak'}));
} finally {
  await browser.close();
}
