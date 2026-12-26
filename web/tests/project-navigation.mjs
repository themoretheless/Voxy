// Load a packaged dynamic-navigation fixture and verify browser replanning:
// progress preservation, obstacle add/move/remove, route publication and status.
import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { basename, resolve } from 'node:path';
import { projectBrowser } from './project-browser.mjs';

const [port, url, fixture, statePath, screenshotPath] = process.argv.slice(2);
assert.ok(port && url && fixture && statePath,
  'Usage: node project-navigation.mjs CDP_PORT GAME_URL NAVIGATION_VPAK STATE_JSON [SCREENSHOT_PNG]');
const packageName = basename(fixture);
const moduleUrl = new URL('pkg/voxy_web.js', url).href;
const browser = await projectBrowser(port);
const { errors, evaluate, waitFor } = browser;
const xz = point => [point[0], point[2]];

async function navigationSnapshot() {
  return JSON.parse(await evaluate(`(() => {
    const engine = window.testNav.engine;
    return JSON.stringify({
      ticks: window.testNav.ticks,
      status: JSON.parse(engine.project_navigation_status()),
      snapshot: JSON.parse(engine.project_navigation_snapshot()),
    });
  })()`));
}

async function fullState() {
  return JSON.parse(await evaluate(`(() => {
    const engine = window.testNav.engine;
    return JSON.stringify({
      ticks: window.testNav.ticks,
      status: JSON.parse(engine.project_navigation_status()),
      snapshot: JSON.parse(engine.project_navigation_snapshot()),
      scene: JSON.parse(engine.project_game_state()),
    });
  })()`));
}

function stateView(state) {
  const npc = state.scene.objects.find(object => object.id === 'npc');
  return {
    ticks: state.ticks,
    status: state.status,
    snapshot: state.snapshot,
    npc: {
      translation: npc?.translation ?? null,
      route: npc?.components?.['game.npc-route.v1'] ?? null,
    },
  };
}

function checkPublished(state) {
  const npc = state.scene.objects.find(object => object.id === 'npc');
  assert.ok(npc, 'authored NPC missing from captured state');
  const owner = state.snapshot.owners.find(candidate => candidate.object === 'npc');
  assert.ok(owner, 'NPC owner missing from navigation snapshot');
  assert.deepEqual(state.status, state.snapshot.status, 'status and snapshot status differ');
  const published = npc.components['game.npc-route.v1']?.waypoints;
  assert.deepEqual(published, owner.route?.waypoints, 'published NpcRoute and snapshot route differ');
  assert.deepEqual(
    npc.translation.map(Math.fround),
    owner.position.map(Math.fround),
    'published NPC translation and snapshot position differ');
}

async function driveUntil(predicate, label, maxTicks = 220) {
  for (let index = 0; index < maxTicks; index++) {
    await evaluate('driveNavFrames(1)');
    const state = await navigationSnapshot();
    if (predicate(state)) return state;
  }
  throw Error('Timed out waiting for ' + label + ': ' + JSON.stringify(await navigationSnapshot()));
}

try {
  await browser.open(url, `
    (() => {
      const frames = new Map();
      let next = 0;
      let time = 0;
      window.requestAnimationFrame = callback => { frames.set(++next, callback); return next; };
      window.cancelAnimationFrame = id => frames.delete(id);
      window.driveNavFrames = count => {
        for (let i = 0; i < count; i++) {
          time += 1000 / 60 + 0.00001;
          const ready = [...frames.values()];
          frames.clear();
          for (const frame of ready) frame(time);
        }
      };
    })();`);
  await evaluate(`(async () => {
    const { WebEngine } = await import(${JSON.stringify(moduleUrl)});
    const advance = WebEngine.prototype.advance_project_frame;
    window.testNav = { ticks: 0, engine: null };
    WebEngine.prototype.advance_project_frame = function(elapsed) {
      const ticks = advance.call(this, elapsed);
      window.testNav.engine = this;
      window.testNav.ticks += ticks;
      return ticks;
    };
    return true;
  })()`);
  await browser.load(resolve(fixture));
  await waitFor(`document.querySelector('#status').textContent === ${JSON.stringify(packageName)}`
    + " || document.querySelector('#status').textContent.startsWith('Could not open')");
  const status = await evaluate("document.querySelector('#status').textContent");
  assert.equal(status, packageName, status);
  await evaluate('driveNavFrames(2)');

  const initial = await fullState();
  checkPublished(initial);
  assert.ok(initial.ticks > 0, 'no project ticks advanced');
  assert.equal(initial.status.revision, 0);
  assert.equal(initial.status.last_state, 'unchanged');
  assert.equal(initial.status.route_count, 1);
  assert.equal(initial.status.rejected_refreshes, 0);
  assert.equal(initial.snapshot.owners.length, 1);
  assert.equal(initial.snapshot.obstacles.length, 0);
  const initialRoute = initial.snapshot.owners[0].route.waypoints;
  assert.deepEqual(initialRoute.map(xz), [
    [0.5, 0.5], [1.5, 0.5], [2.5, 0.5], [3.5, 0.5], [4.5, 0.5],
  ]);

  const progressed = await driveUntil(
    state => state.snapshot.owners[0].position[0] > 1.05,
    'NPC to leave the start cell');
  const progressedState = await fullState();
  checkPublished(progressedState);
  assert.equal(progressed.status.revision, 0);
  assert.equal(progressed.status.last_state, 'unchanged');
  assert.ok(progressed.status.refresh_attempts > initial.status.refresh_attempts);

  // Obstacle behind the moving NPC: geometry rebuilds, but the remaining suffix
  // is unchanged and the active route/cursor progress is preserved.
  const handle = await evaluate(
    'window.testNav.engine.project_navigation_add_obstacle(0.5, 1.0, 0.5, 0.4, 1.0, 0.4)');
  assert.equal(handle, 0);
  await evaluate('driveNavFrames(1)');
  const preserved = await fullState();
  checkPublished(preserved);
  assert.equal(preserved.status.revision, 1);
  assert.equal(preserved.status.last_state, 'rebuilt');
  assert.equal(preserved.status.preserved_routes, 1);
  assert.equal(preserved.status.recomputed_routes, 0);
  assert.equal(preserved.status.removed_routes, 0);
  assert.equal(preserved.status.unreachable_routes, 0);
  assert.equal(preserved.status.rejected_refreshes, 0);
  assert.equal(preserved.status.last_error, null);
  assert.equal(preserved.snapshot.obstacles.length, 1);
  assert.deepEqual(preserved.snapshot.obstacles[0].position, [0.5, 1.0, 0.5]);
  assert.deepEqual(preserved.snapshot.owners[0].route.waypoints, initialRoute);
  const beforeContinue = preserved.snapshot.owners[0].position;
  await evaluate('driveNavFrames(4)');
  const continued = await fullState();
  checkPublished(continued);
  assert.ok(continued.snapshot.owners[0].position[0] > beforeContinue[0] + 0.05,
    'NPC did not continue along the preserved route');
  assert.equal(continued.status.revision, 1);

  // Move the obstacle ahead onto the direct row: replan a detour around it.
  assert.equal(
    await evaluate('window.testNav.engine.project_navigation_move_obstacle(0, 2.5, 1.0, 0.5)'),
    true);
  await evaluate('driveNavFrames(1)');
  const detour = await fullState();
  checkPublished(detour);
  assert.equal(detour.status.revision, 2);
  assert.equal(detour.status.last_state, 'rebuilt');
  assert.equal(detour.status.recomputed_routes, 1);
  assert.equal(detour.status.preserved_routes, 0);
  assert.equal(detour.status.rejected_refreshes, 0);
  assert.deepEqual(detour.snapshot.obstacles[0].position, [2.5, 1.0, 0.5]);
  const detourRoute = detour.snapshot.owners[0].route.waypoints;
  assert.notDeepEqual(detourRoute, initialRoute);
  assert.ok(detourRoute.some(point => point[2] > 1.0), 'detour should use the back row');
  for (const point of detourRoute) {
    assert.ok(!(point[0] > 2.1 && point[0] < 2.9 && point[2] > 0.1 && point[2] < 0.9),
      'detour intersects the obstacle: ' + JSON.stringify(point));
  }
  assert.deepEqual(xz(detourRoute.at(-1)), [4.5, 0.5]);

  // Move the obstacle to the back row: the direct row opens and replans.
  await evaluate('driveNavFrames(4)');
  assert.equal(
    await evaluate('window.testNav.engine.project_navigation_move_obstacle(0, 2.5, 1.0, 1.5)'),
    true);
  await evaluate('driveNavFrames(1)');
  const direct = await fullState();
  checkPublished(direct);
  assert.equal(direct.status.revision, 3);
  assert.equal(direct.status.last_state, 'rebuilt');
  assert.equal(direct.status.recomputed_routes, 1);
  assert.equal(direct.status.preserved_routes, 0);
  assert.deepEqual(direct.snapshot.obstacles[0].position, [2.5, 1.0, 1.5]);
  const directRoute = direct.snapshot.owners[0].route.waypoints;
  assert.deepEqual(directRoute.map(xz), [
    [1.5, 0.5], [2.5, 0.5], [3.5, 0.5], [4.5, 0.5],
  ]);

  // Remove the obstacle while the route is already clear: rebuild preserves it.
  await evaluate('driveNavFrames(4)');
  assert.equal(
    await evaluate('window.testNav.engine.project_navigation_remove_obstacle(0)'),
    true);
  assert.equal(
    await evaluate('window.testNav.engine.project_navigation_remove_obstacle(0)'),
    false);
  await evaluate('driveNavFrames(1)');
  const cleared = await fullState();
  checkPublished(cleared);
  assert.equal(cleared.status.revision, 4);
  assert.equal(cleared.status.last_state, 'rebuilt');
  assert.equal(cleared.status.preserved_routes, 1);
  assert.equal(cleared.status.recomputed_routes, 0);
  assert.equal(cleared.status.rejected_refreshes, 0);
  assert.equal(cleared.snapshot.obstacles.length, 0);
  assert.deepEqual(cleared.snapshot.owners[0].route.waypoints, directRoute);

  const final = await driveUntil(
    state => state.snapshot.owners[0].position[0] > 4.45,
    'NPC to reach the goal');
  assert.equal(final.status.revision, 4);
  assert.equal(final.status.last_state, 'unchanged');
  assert.equal(final.status.route_count, 1);
  assert.deepEqual(final.snapshot.owners[0].route.waypoints, directRoute);
  assert.ok(Math.abs(final.snapshot.owners[0].position[0] - 4.5) < 0.1,
    JSON.stringify(final.snapshot.owners[0].position));
  assert.ok(Math.abs(final.snapshot.owners[0].position[2] - 0.5) < 0.12,
    JSON.stringify(final.snapshot.owners[0].position));
  const finalState = await fullState();
  checkPublished(finalState);
  const backend = await evaluate('window.testNav.engine.backend()');
  if (screenshotPath) await browser.capture(screenshotPath);
  assert.deepEqual(errors, []);
  writeFileSync(statePath, JSON.stringify({
    package: packageName,
    status,
    backend,
    ticks: final.ticks,
    handle,
    initialRoute,
    detourRoute,
    directRoute,
    stages: {
      initial: stateView(initial),
      progressed: stateView(progressedState),
      preserved: stateView(preserved),
      continued: stateView(continued),
      detour: stateView(detour),
      direct: stateView(direct),
      cleared: stateView(cleared),
      final: stateView(finalState),
    },
    screenshot: screenshotPath ? basename(screenshotPath) : null,
  }));
} finally {
  await browser.close();
}
