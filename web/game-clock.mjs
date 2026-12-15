// Some WebGPU device losses also suspend animation callbacks on a visible
// page. Keep one pending animation callback and let it reclaim the clock.
export function gameClock({advance, lost, recover}, host = window) {
  let animation = null;
  let timer = null;
  let lastFrame = 0;
  let generation = 0;
  let deviceReplaced = false;

  function stop() {
    generation++;
    if (animation !== null) host.cancelAnimationFrame(animation);
    if (timer !== null) host.clearTimeout(timer);
    animation = timer = null;
  }

  function schedule(g) {
    animation = host.requestAnimationFrame(time => {
      if (g !== generation) return;
      lastFrame = host.performance.now();
      const more = advance(time);
      if (g !== generation) return;
      if (more) schedule(g);
      else stop();
    });
  }

  function monitor(g) {
    if (g !== generation) return;
    const now = host.performance.now();
    const stalled = now - lastFrame >= 1000 && !host.document.hidden;
    if (stalled && lost()) {
      stop();
      recover();
      return;
    }
    const backup = stalled && deviceReplaced;
    if (backup && !advance(now)) {
      if (g === generation) stop();
      return;
    }
    if (g === generation) {
      timer = host.setTimeout(() => monitor(g), backup ? 1000 / 60 : 1000);
    }
  }

  function start(recovering = false) {
    stop();
    deviceReplaced ||= recovering;
    const g = generation;
    lastFrame = host.performance.now();
    schedule(g);
    timer = host.setTimeout(() => monitor(g), 1000);
  }

  return {start, stop};
}
