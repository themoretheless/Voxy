// Trigger-exit browser scenario: four authored trigger decals enter on tick 1.
// Two exit triggers disable their collider group via SceneSwitch, so tick 2
// emits TriggerPhase::Exit: despawn_on_exit removes those runtime decals while
// the hold trigger expires normally and the keep trigger remains visible.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [port, url, fixture, statePath, enterPath, afterPath, latePath] = process.argv.slice(2);
assert.ok(port && url && fixture && statePath && enterPath && afterPath && latePath,
  'Usage: node project-decals-exit.mjs CDP_PORT GAME_URL EXIT_VPAK STATE_JSON ENTER_PNG AFTER_PNG LATE_PNG');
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
      window.driveDecalFrames = count => {
        for (let i = 0; i < count; i++) {
          time += 1000 / 60 + 0.00001;
          const ready = [...frames.values()];
          frames.clear();
          for (const frame of ready) frame(time);
        }
      };
    })();`);
  await evaluate(`(async () => {
    const {WebEngine} = await import(${JSON.stringify(moduleUrl)});
    const advance = WebEngine.prototype.advance_project_frame;
    window.testDecals = {ticks: 0, engine: null};
    WebEngine.prototype.advance_project_frame = function(elapsed) {
      const ticks = advance.call(this, elapsed);
      window.testDecals.engine = this;
      window.testDecals.ticks += ticks;
      return ticks;
    };
    return true;
  })()`);
  await browser.load(resolve(fixture));
  await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(packageName)}`
    + " || document.querySelector('#status').textContent.startsWith('Could not open')");
  const status = await evaluate("document.querySelector('#status').textContent");
  assert.equal(status, packageName, status);
  const canvas = await evaluate(`(() => {
    const element = document.querySelector('canvas');
    const r = element.getBoundingClientRect();
    return {
      x: r.x, y: r.y, width: r.width, height: r.height, scale: 1,
      backingWidth: element.width, backingHeight: element.height,
    };
  })()`);
  const clip = { x: canvas.x, y: canvas.y, width: canvas.width, height: canvas.height, scale: 1 };
  const state = () => evaluate('window.testDecals.engine.project_game_state()').then(JSON.parse);
  const ticks = () => evaluate('window.testDecals.ticks');
  const decal = object => object.components['game.decal-3d.v1'];
  const runtime = snapshot => snapshot.objects
    .filter(object => object.id.startsWith('runtime-decal-'))
    .map(object => ({
      id: object.id,
      texture: decal(object).texture ?? null,
      color: decal(object).color,
      lifetime: decal(object).lifetime ?? null,
      size: decal(object).size,
    }))
    .sort((left, right) => left.id.localeCompare(right.id));
  const object = (snapshot, id) => snapshot.objects.find(candidate => candidate.id === id);

  for (let attempt = 0; attempt < 10 && (await ticks()) < 1; attempt++) {
    await evaluate('driveDecalFrames(1)');
  }
  assert.equal(await ticks(), 1, 'expected exactly one tick after trigger entry');
  const enterState = await state();
  const enterRuntime = runtime(enterState);
  assert.equal(enterRuntime.length, 4, JSON.stringify(enterRuntime));
  const hold = enterRuntime.find(item => item.texture === 'decal-trigger' && item.lifetime === 0.75);
  const exitTextured = enterRuntime.find(item => item.texture === 'decal-trigger' && item.lifetime === 10);
  const exitUntextured = enterRuntime.find(item => item.texture === null && item.lifetime === 10);
  const keep = enterRuntime.find(item => item.texture === 'decal-soot' && item.lifetime === 10);
  for (const [name, item] of [['hold', hold], ['exitTextured', exitTextured],
    ['exitUntextured', exitUntextured], ['keep', keep]]) {
    assert.ok(item, `missing ${name} runtime decal: ${JSON.stringify(enterRuntime)}`);
  }
  assert.deepEqual(exitUntextured.color, [1, 1, 0, 1]);
  assert.equal(new Set(enterRuntime.map(item => item.id)).size, 4);
  for (const id of ['hold-collider', 'exit-textured-collider',
    'exit-untextured-collider', 'exit-keep-collider']) {
    assert.ok(object(enterState, id), `missing authored collider ${id}`);
  }
  assert.equal(object(enterState, 'hold-collider').active, true);
  assert.equal(object(enterState, 'exit-textured-collider').active, false);
  assert.equal(object(enterState, 'exit-untextured-collider').active, false);
  assert.equal(object(enterState, 'exit-keep-collider').active, false);
  assert.equal(object(enterState, 'hold-trigger').components['game.trigger-decal-3d.v1'].despawn_on_exit, true);
  assert.equal(object(enterState, 'exit-textured-trigger').components['game.trigger-decal-3d.v1'].despawn_on_exit, true);
  assert.equal(object(enterState, 'exit-untextured-trigger').components['game.trigger-decal-3d.v1'].despawn_on_exit, true);
  assert.equal(object(enterState, 'exit-keep-trigger').components['game.trigger-decal-3d.v1'].despawn_on_exit, false);
  assert.equal(object(enterState, 'missing').components['game.decal-3d.v1'].texture, 'decal-missing');
  assert.equal(object(enterState, 'oversized').components['game.decal-3d.v1'].texture, 'decal-oversized');
  const enterTicks = await ticks();
  await browser.capture(enterPath, clip);

  await evaluate('driveDecalFrames(1)');
  const afterTicks = await ticks();
  assert.equal(afterTicks, 2, 'expected exactly two ticks after trigger exit');
  const afterState = await state();
  const afterRuntime = runtime(afterState);
  assert.deepEqual(afterRuntime.map(item => item.id).sort(), [hold.id, keep.id].sort());
  assert.equal(object(afterState, exitTextured.id), undefined, 'exit textured decal node must be removed');
  assert.equal(object(afterState, exitUntextured.id), undefined, 'exit untextured decal node must be removed');
  await browser.capture(afterPath, clip);

  await evaluate('driveDecalFrames(60)');
  const lateTicks = await ticks();
  assert.ok(lateTicks >= afterTicks + 60, `ticks did not advance: ${lateTicks}`);
  const lateState = await state();
  const lateRuntime = runtime(lateState);
  assert.deepEqual(lateRuntime.map(item => item.id).sort(), [hold.id, keep.id].sort());
  // Expired finite decal stays present while suppressed; exit-keep is still live.
  assert.ok(object(lateState, hold.id), 'expired hold decal node must remain while suppressed');
  assert.ok(object(lateState, keep.id), 'exit-keep decal must remain visible after exit');
  await browser.capture(latePath, clip);
  assert.deepEqual(errors, []);
  writeFileSync(statePath, JSON.stringify({
    package: packageName,
    status,
    backend: await evaluate('window.testDecals.engine.backend()'),
    ticks: { enter: enterTicks, after: afterTicks, late: lateTicks },
    canvas,
    runtime: { enter: enterRuntime, after: afterRuntime, late: lateRuntime },
    ids: { hold: hold.id, exitTextured: exitTextured.id, exitUntextured: exitUntextured.id, keep: keep.id },
    colliders: {
      enter: {
        hold: object(enterState, 'hold-collider').active,
        exitTextured: object(enterState, 'exit-textured-collider').active,
        exitUntextured: object(enterState, 'exit-untextured-collider').active,
        exitKeep: object(enterState, 'exit-keep-collider').active,
      },
      after: {
        hold: object(afterState, 'hold-collider').active,
        exitTextured: object(afterState, 'exit-textured-collider').active,
        exitUntextured: object(afterState, 'exit-untextured-collider').active,
        exitKeep: object(afterState, 'exit-keep-collider').active,
      },
    },
    captures: {
      enter: basename(enterPath),
      after: basename(afterPath),
      late: basename(latePath),
    },
  }));
} finally {
  await browser.close();
}
