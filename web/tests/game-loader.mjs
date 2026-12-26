import assert from 'node:assert/strict';
import test from 'node:test';
import {gameLoader} from '../game-loader.mjs';

function setup() {
  const calls = [];
  const device = {
    async prepare_project_package([id]) {
      calls.push(['prepare', id]);
      return {id, free() { calls.push(['free', id]); }};
    },
    install_project_package({id}) { calls.push(['install', id]); },
  };
  const host = {device};
  const loader = gameLoader({
    current: () => host.device,
    opening() {},
    success(file) { calls.push(['success', file.name]); },
    failure(file, error) { calls.push(['failure', file.name, String(error)]); },
  });
  const file = (id, wait) => ({
    name: String(id),
    size: 1,
    async arrayBuffer() {
      calls.push(['read', id]);
      await wait;
      return Uint8Array.of(id).buffer;
    },
  });
  return {calls, host, device, loader, file};
}

test('100 requests during one read retain only the last file', async () => {
  const {loader, file, calls} = setup();
  const read = Promise.withResolvers();
  const drained = loader.open(file(1, read.promise));
  await Promise.resolve();
  for (let i = 2; i <= 101; ++i) assert.equal(loader.open(file(i)), drained);
  assert.deepEqual(calls, [['read', 1]]);
  read.resolve();
  await drained;
  assert.deepEqual(calls, [
    ['read', 1], ['read', 101], ['prepare', 101], ['install', 101], ['success', '101'],
  ]);
});

for (const reason of ['replaced', 'cancelled', 'device lost', 'stale error']) {
  test('discard pending validation when ' + reason, async () => {
    const {loader, file, calls, device, host} = setup();
    const started = Promise.withResolvers();
    const finish = Promise.withResolvers();
    const prepare = device.prepare_project_package;
    device.prepare_project_package = async bytes => {
      device.prepare_project_package = prepare;
      started.resolve();
      await finish.promise;
      return prepare(bytes);
    };
    const drained = loader.open(file(1));
    await started.promise;
    if (reason === 'cancelled') loader.cancel();
    else if (reason === 'device lost') host.device = {...device};
    else loader.open(file(2));
    if (reason === 'stale error') finish.reject(new Error('superseded'));
    else finish.resolve();
    await drained;
    const expected = [['read', 1]];
    if (reason !== 'stale error') expected.push(['prepare', 1], ['free', 1]);
    if (reason === 'replaced' || reason === 'stale error')
      expected.push(['read', 2], ['prepare', 2], ['install', 2], ['success', '2']);
    assert.deepEqual(calls, expected);
  });
}

test('limit before read, report asynchronous rejection, then open again', async () => {
  const {loader, file, calls, device} = setup();
  await loader.open({...file(1), size: 256 * 1024 * 1024 + 1});
  const prepare = device.prepare_project_package;
  device.prepare_project_package = async () => { throw new Error('validation'); };
  await loader.open(file(2));
  device.prepare_project_package = prepare;
  await loader.open(file(3));
  assert.deepEqual(calls, [
    ['failure', '1', 'Error: Package exceeds 256 MiB'],
    ['read', 2], ['failure', '2', 'Error: validation'],
    ['read', 3], ['prepare', 3], ['install', 3], ['success', '3'],
  ]);
});
