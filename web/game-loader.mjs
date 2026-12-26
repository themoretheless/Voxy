const packageLimit = 256 * 1024 * 1024;

// One upload at a time. During a read or driver validation, retain only
// the newest File handle. The current game can keep submitting frames.
export function gameLoader({current, opening, success, failure}) {
  let latest = null;
  let work = null;

  async function drain() {
    try {
      while (latest) {
        const request = latest;
        const {file} = request;
        try {
          if (file.size > packageLimit) throw new Error("Package exceeds 256 MiB");
          const bytes = new Uint8Array(await file.arrayBuffer());
          if (latest !== request) continue;
          const engine = current();
          const candidate = await engine.prepare_project_package(bytes);
          if (latest !== request || engine !== current()) {
            candidate.free();
            if (latest === request) latest = null;
            continue;
          }
          engine.install_project_package(candidate);
        } catch (error) {
          if (latest === request) {
            latest = null;
            failure(file, error);
          }
          continue;
        }
        latest = null;
        success(file);
      }
    } finally {
      work = null;
    }
  }

  function open(file) {
    latest = {file};
    opening(file);
    work ??= Promise.resolve().then(drain);
    return work;
  }
  function cancel() {
    latest = null;
  }
  return {open, cancel};
}
