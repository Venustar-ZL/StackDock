import { test } from 'node:test';
import assert from 'node:assert/strict';
import { launchCount, launchPhase, otherPorts, servicePort, totalLaunch } from '../src/utils/launch.ts';
import { nextError } from '../src/pages/dock/layout.ts';
import { failureLine } from '../src/utils/diagnostics.ts';
import { formatMemoryMb } from '../src/utils/memory.ts';
import { pushToast } from '../src/app/useToasts.ts';

const T0 = Date.parse('2026-01-01T00:00:00Z');
const at = (seconds) => new Date(T0 + seconds * 1000).toISOString();
const web = { id: 'web', expected_port: 5173 };
const snap = (patch) => ({
  service_id: 'web', status: 'running', started_at: at(0), ready_at: null,
  detected_ports: [], is_prebuilding: false, ...patch,
});
const phase = (patch, seconds, batch) => launchPhase(web, snap(patch), batch, T0 + seconds * 1000);

test('a service with an expected port is only ready once that port is open', () => {
  assert.deepEqual(phase({}, 5), { kind: 'waiting', port: 5173, other: null });
  assert.deepEqual(phase({ detected_ports: [5174] }, 5), { kind: 'waiting', port: 5173, other: 5174 });
  assert.deepEqual(phase({ ready_at: at(12) }, 13), { kind: 'ready', seconds: 12 });
  assert.equal(phase({ ready_at: at(12) }, 23), null);
  // A wrong port setting does not leave the row waiting forever.
  assert.equal(phase({}, 200), null);
});

test('a port mismatch is reported until the setting matches or the service stops', () => {
  const up = snap({ ready_at: at(6), actual_port: 5174 });
  assert.equal(phase({ ready_at: at(6), actual_port: 5174 }, 7).kind, 'ready');
  assert.deepEqual(otherPorts(web, up), [5174]);
  assert.deepEqual(otherPorts({ expected_port: 5174 }, up), []);
  assert.deepEqual(otherPorts({ expected_port: null }, up), []);
  assert.deepEqual(otherPorts(web, { ...up, status: 'stopped' }), []);
  assert.deepEqual(otherPorts(web, snap({})), []);
  const several = snap({ candidate_ports: [5174, 6174] });
  assert.deepEqual(otherPorts(web, several), [5174, 6174]);
  assert.deepEqual(otherPorts({ expected_port: 6174 }, several), []);
});

test('a running service keeps the port it was started with when the setting changes', () => {
  const changed = { id: 'web', expected_port: 6000 };
  assert.equal(servicePort(changed, snap({ launch_port: 5173 })), 5173);
  assert.equal(servicePort(changed, snap({ launch_port: 5173, actual_port: 5174 })), 5174);
  assert.equal(servicePort(changed, snap({ launch_port: 5173, status: 'stopped' })), 6000);
  assert.equal(servicePort(changed, undefined), 6000);
  const waiting = launchPhase(changed, snap({ launch_port: 5173 }), undefined, T0 + 5000);
  assert.equal(waiting.port, 5173);
});

test('build, queue and failure states are told apart', () => {
  const batch = { queued: ['web'] };
  assert.equal(phase({ is_prebuilding: true }, 5).kind, 'building');
  assert.equal(phase({ status: 'starting' }, 0).kind, 'starting');
  assert.equal(phase({ status: 'stopped' }, 0, batch).kind, 'queued');
  assert.equal(phase({ status: 'stopping' }, 0, batch), null);
  assert.equal(phase({ status: 'crashed', is_prebuilding: true }, 9).kind, 'buildFailed');
  assert.equal(phase({ status: 'crashed' }, 9).kind, 'startFailed');
  assert.equal(phase({ status: 'crashed', ready_at: at(3) }, 9).kind, 'crashed');
  assert.equal(launchPhase(web, undefined, undefined, T0), null);
});

test('the launch count covers failed services and ends when nothing is pending', () => {
  const services = ['a', 'b', 'c', 'idle'].map((id) => ({ id, expected_port: 80 }));
  const snaps = {
    a: snap({ ready_at: at(1) }),
    b: snap({ status: 'crashed' }),
    c: snap({}),
  };
  assert.deepEqual(launchCount(services, snaps, undefined, T0 + 5000), { ready: 1, total: 3 });
  snaps.c = snap({ ready_at: at(4) });
  assert.equal(launchCount(services, snaps, undefined, T0 + 5000), null);
});

test('the sidebar adds up only the projects that are being started', () => {
  const services = ['a', 'b', 'c'].map((id) => ({ ...web, id, project_id: id === 'c' ? 'idle' : 'busy' }));
  const snaps = { a: snap({ ready_at: at(4) }), b: snap({}), c: snap({ ready_at: at(1) }) };
  assert.deepEqual(totalLaunch(services, snaps, [], T0 + 5000), { ready: 1, total: 2 });
  assert.equal(totalLaunch(services, { ...snaps, b: snap({ ready_at: at(4) }) }, [], T0 + 5000), null);
});

test('memory switches to GB once MB gets hard to read', () => {
  assert.equal(formatMemoryMb(88.24), '88.2 MB');
  assert.equal(formatMemoryMb(1023), '1023 MB');
  assert.equal(formatMemoryMb(2519), '2.5 GB');
  assert.equal(formatMemoryMb(0), '');
});

const line = (seq, level, text = '', stream = 'stdout') => ({ seq, level, text, stream });

test('error navigation stops at every counted error, skips stack traces and wraps around', () => {
  const logs = [line(1, 'info'), line(2, 'error'), line(3, 'error'), line(4, 'info'), line(5, 'error')];
  assert.equal(nextError(logs, null, -1), 5);
  assert.equal(nextError(logs, 5, -1), 3);
  assert.equal(nextError(logs, 3, -1), 2);
  assert.equal(nextError(logs, 2, 1), 3);
  assert.equal(nextError(logs, 3, 1), 5);
  assert.equal(nextError(logs, 5, 1), 2);
  assert.equal(nextError([line(1, 'info')], null, 1), null);
  const trace = { ...line(6, 'error'), detail: true };
  assert.equal(nextError([...logs, trace, line(7, 'error')], 5, 1), 7);
});

test('a failure points at a known cause, else the last error of that run', () => {
  const start = line(3, 'info', '▶ start', 'system');
  const old = [line(1, 'error', 'old'), start];
  assert.equal(failureLine([...old, line(4, 'error', 'EADDRINUSE'), line(5, 'error', 'bye')], 'crashed'), 4);
  assert.equal(failureLine([...old, line(4, 'error', 'odd'), line(5, 'info', 'bye')], 'crashed'), 4);
  assert.equal(failureLine([...old, line(4, 'info', 'only line')], 'crashed'), 4);
  const trace = [
    line(4, 'error', 'Error: listen EADDRINUSE'),
    line(5, 'warn', '    at listen (net.js:1)'),
    line(6, 'warn', "  code: 'EADDRINUSE'"),
  ];
  assert.equal(failureLine([...old, ...trace], 'crashed'), 4);
  assert.equal(failureLine([], 'crashed'), null);
});

test('errors stack, repeats do not, and a success replaces the previous success', () => {
  const add = (list, id, msg, tone, topic) => pushToast(list, { id, msg, tone, topic });
  let list = add([], 1, 'saved', 'ok');
  list = add(list, 2, 'x failed', 'error', 'service:x');
  list = add(list, 3, 'boom', 'error');
  list = add(list, 4, 'boom', 'error');
  list = add(list, 5, 'x crashed', 'error', 'service:x');
  list = add(list, 6, 'done', 'ok');
  assert.deepEqual(list.map((item) => item.id), [4, 5, 6]);
});
