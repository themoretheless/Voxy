// Movement-driven decal trigger scenario: the player CharacterBody walks along
// +X with KeyD through three trigger stations. Station 1 spawns a fading blue
// untextured decal (0.5 s) and a textured cyan decal; after the player pauses
// inside, the blue decal expires/suppresses, then walking out removes both
// runtime nodes via trigger exit. Station 2 spawns an untextured yellow exit
// decal; station 3 spawns a magenta despawn_on_exit=false decal that remains
// after the player exits.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [port, url, fixture, statePath, enterPath, fadedPath, afterExitPath,
  untexturedPath, keepPath, keepExitPath] = process.argv.slice(2);
assert.ok(port && url && fixture && statePath && enterPath && fadedPath && afterExitPath
  && untexturedPath && keepPath && keepExitPath,
  'Usage: node project-decals-walk.mjs CDP_PORT GAME_URL WALK_VPAK STATE_JSON '
  + 'ENTER_PNG FADED_PNG AFTER_EXIT_PNG UNTEXTURED_PNG KEEP_PNG KEEP_EXIT_PNG');
const packageName = basename(fixture);
const moduleUrl = new URL('pkg/voxy_web.js', url).href;
const browser = await projectBrowser(port);
const { errors, evaluate, waitFor, key } = browser;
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
  const frame = () => evaluate(`(() => {
    driveDecalFrames(1);
    const t = window.testDecals;
    return {ticks: t.ticks, state: JSON.parse(t.engine.project_game_state())};
  })()`);
  const currentState = () => evaluate(`JSON.parse(window.testDecals.engine.project_game_state())`);
  const object = (snapshot, id) => snapshot.objects.find(candidate => candidate.id === id);
  const decalComponent = object => object.components['game.decal-3d.v1'];
  const runtime = snapshot => snapshot.objects
    .filter(object => object.id.startsWith('runtime-decal-'))
    .map(object => ({
      id: object.id,
      texture: decalComponent(object).texture ?? null,
      color: decalComponent(object).color,
      lifetime: decalComponent(object).lifetime ?? null,
      size: decalComponent(object).size,
    }))
    .sort((left, right) => left.id.localeCompare(right.id));
  const playerX = snapshot => object(snapshot, 'player').translation[0];
  const summarize = (ticks, snapshot) => ({
    ticks,
    player: object(snapshot, 'player').translation,
    runtime: runtime(snapshot),
  });
  const waitForState = async (label, limit, predicate) => {
    for (let attempt = 0; attempt < limit; attempt++) {
      const result = await frame();
      if (predicate(result.state, result.ticks)) return result;
    }
    const last = await currentState();
    throw Error(`timed out waiting for ${label}: `
      + JSON.stringify({player: object(last, 'player')?.translation, runtime: runtime(last),
        ticks: await evaluate('window.testDecals.ticks')}));
  };

  // Settle one zero-elapsed frame so the engine hook is attached.
  const startFrame = await frame();
  const start = summarize(startFrame.ticks, startFrame.state);
  assert.ok(playerX(startFrame.state) < -3.9, `unexpected start x: ${playerX(startFrame.state)}`);
  for (const id of ['walk-fade-trigger', 'walk-textured-trigger',
    'walk-untextured-trigger', 'walk-keep-trigger']) {
    assert.ok(object(startFrame.state, id), `missing authored trigger ${id}`);
  }
  const authored = Object.fromEntries(['walk-fade-trigger', 'walk-textured-trigger',
    'walk-untextured-trigger', 'walk-keep-trigger'].map(id => {
    const component = object(startFrame.state, id).components['game.trigger-decal-3d.v1'];
    return [id, {
      texture: component.decal.texture ?? null,
      color: component.decal.color,
      lifetime: component.decal.lifetime ?? null,
      despawn_on_exit: component.despawn_on_exit,
    }];
  }));
  assert.deepEqual(authored['walk-fade-trigger'], {
    texture: null, color: [0.25, 0.5, 1, 1], lifetime: 0.5, despawn_on_exit: true,
  });
  assert.deepEqual(authored['walk-textured-trigger'], {
    texture: 'decal-trigger', color: [1, 1, 1, 1], lifetime: 10, despawn_on_exit: true,
  });
  assert.deepEqual(authored['walk-untextured-trigger'], {
    texture: null, color: [1, 1, 0, 1], lifetime: 10, despawn_on_exit: true,
  });
  assert.deepEqual(authored['walk-keep-trigger'], {
    texture: 'decal-soot', color: [1, 1, 1, 1], lifetime: 10, despawn_on_exit: false,
  });

  // Walk into station 1 (trigger x range [-3.2,-1.8], player half width 0.25).
  await key('KeyD', 'd', 68, true);
  const enterFrame = await waitForState('station 1 enter', 120,
    state => runtime(state).length >= 2);
  const enter = summarize(enterFrame.ticks, enterFrame.state);
  assert.equal(enter.runtime.length, 2, JSON.stringify(enter.runtime));
  const fade = enter.runtime.find(item => item.texture === null && item.lifetime === 0.5);
  const textured = enter.runtime.find(item => item.texture === 'decal-trigger');
  assert.ok(fade, `missing fading blue decal: ${JSON.stringify(enter.runtime)}`);
  assert.ok(textured, `missing textured cyan decal: ${JSON.stringify(enter.runtime)}`);
  assert.deepEqual(fade.color, [0.25, 0.5, 1, 1]);
  assert.ok(enter.player[0] >= -3.46 && enter.player[0] <= -1.54,
    `player not inside station 1 on enter: ${enter.player[0]}`);
  await browser.capture(enterPath, clip);

  // Stop inside the trigger and let the 0.5 s fade expire while still inside.
  await key('KeyD', 'd', 68, false);
  await evaluate('driveDecalFrames(45)');
  const fadedFrame = {ticks: await evaluate('window.testDecals.ticks'),
    state: await currentState()};
  const faded = summarize(fadedFrame.ticks, fadedFrame.state);
  assert.equal(faded.runtime.length, 2,
    `expired decal node must remain suppressed: ${JSON.stringify(faded.runtime)}`);
  assert.deepEqual(faded.runtime.map(item => item.id).sort(),
    enter.runtime.map(item => item.id).sort());
  assert.ok(faded.player[0] >= -3.46 && faded.player[0] <= -1.54,
    `player drifted out of station 1 during fade wait: ${faded.player[0]}`);
  await browser.capture(fadedPath, clip);

  // Walk out of station 1; both exit-trigger decals (including the suppressed
  // blue one) are removed from the scene graph.
  await key('KeyD', 'd', 68, true);
  const afterExitFrame = await waitForState('station 1 exit removal', 120,
    state => runtime(state).length === 0);
  const afterExit = summarize(afterExitFrame.ticks, afterExitFrame.state);
  assert.equal(afterExit.runtime.length, 0);
  assert.ok(afterExit.player[0] > -1.6,
    `player did not leave station 1: ${afterExit.player[0]}`);
  for (const id of [fade.id, textured.id]) {
    assert.equal(object(afterExitFrame.state, id), undefined,
      `exit should have removed ${id}`);
  }
  await browser.capture(afterExitPath, clip);

  // Station 2: untextured yellow exit decal.
  const untexturedFrame = await waitForState('station 2 untextured enter', 120,
    state => runtime(state).length === 1
      && runtime(state)[0].texture === null && runtime(state)[0].color[1] === 1);
  const untextured = summarize(untexturedFrame.ticks, untexturedFrame.state);
  assert.equal(untextured.runtime.length, 1);
  assert.deepEqual(untextured.runtime[0].color, [1, 1, 0, 1]);
  assert.ok(untextured.player[0] >= -0.96 && untextured.player[0] <= 0.96,
    `player not inside station 2: ${untextured.player[0]}`);
  await browser.capture(untexturedPath, clip);

  // Station 3: textured magenta despawn_on_exit=false decal.
  const keepFrame = await waitForState('station 3 keep enter', 160,
    state => runtime(state).length === 1
      && runtime(state)[0].texture === 'decal-soot');
  const keep = summarize(keepFrame.ticks, keepFrame.state);
  assert.equal(keep.runtime.length, 1);
  assert.equal(keep.runtime[0].texture, 'decal-soot');
  assert.ok(keep.player[0] >= 1.54 && keep.player[0] <= 3.46,
    `player not inside station 3: ${keep.player[0]}`);
  await browser.capture(keepPath, clip);

  // Keep walking past station 3's exit boundary; the keep decal remains.
  const keepExit = await waitForState('station 3 exit (keep remains)', 120,
    state => playerX(state) > 3.6);
  await key('KeyD', 'd', 68, false);
  await evaluate('driveDecalFrames(3)');
  const keepExitState = await currentState();
  const keepExitSummary = summarize(await evaluate('window.testDecals.ticks'), keepExitState);
  assert.ok(playerX(keepExitState) > 3.6,
    `player did not walk out of station 3: ${playerX(keepExitState)}`);
  assert.equal(keepExitSummary.runtime.length, 1);
  assert.equal(keepExitSummary.runtime[0].id, keep.runtime[0].id,
    'despawn_on_exit=false decal must remain after exit');
  assert.deepEqual(keepExitSummary.runtime[0], keep.runtime[0]);
  assert.ok(object(keepExitState, keep.runtime[0].id),
    'keep runtime decal node must remain after exit');
  await browser.capture(keepExitPath, clip);
  assert.deepEqual(errors, []);
  writeFileSync(statePath, JSON.stringify({
    package: packageName,
    status,
    backend: await evaluate('window.testDecals.engine.backend()'),
    canvas,
    authored,
    milestones: {
      start,
      enter,
      faded,
      after_exit: afterExit,
      untextured,
      keep,
      keep_exit: keepExitSummary,
    },
    keep_ticks: {before_exit: keepExit.ticks, after_exit: keepExitSummary.ticks},
    captures: {
      enter: basename(enterPath),
      faded: basename(fadedPath),
      after_exit: basename(afterExitPath),
      untextured: basename(untexturedPath),
      keep: basename(keepPath),
      keep_exit: basename(keepExitPath),
    },
  }));
} finally {
  await browser.close();
}
