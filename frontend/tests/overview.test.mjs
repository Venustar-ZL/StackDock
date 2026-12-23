import { test } from 'node:test';
import assert from 'node:assert/strict';
import { canFreePorts, portTargets, unexpectedConflicts } from '../src/utils/ports.ts';
import { searchSets } from '../src/utils/workflows.ts';

test('only ports taken from a service that needs its own process are reported', () => {
  const entry = (port, managed, expected) => ({
    port, managed_service_id: managed, expected_by_services: expected,
  });
  const services = [
    { id: 'api', expected_port: 8080 },
    { id: 'db', expected_port: 5432 },
    { id: 'web', expected_port: 5173 },
  ];
  const entries = [
    entry(8080, null, ['api']),
    entry(5432, null, ['db']),
    entry(5173, 'web', ['web']),
    entry(9999, null, []),
  ];
  const ports = (external) =>
    unexpectedConflicts(entries, services, new Set(external)).map((e) => e.port);
  assert.deepEqual(ports(['db']), [8080]);
  assert.deepEqual(ports([]), [8080, 5432]);
});

test('launch sets are found by name, project and kind', () => {
  const sets = [
    { project: 'p1', name: '订单联调', ids: ['a'] },
    { project: 'p2', name: 'smoke', ids: ['b'] },
  ];
  const names = (query) =>
    searchSets(sets, query, { p1: 'mall', p2: 'platform' }, 'Launch set').map((s) => s.name);
  assert.deepEqual(names('mall 订单'), ['订单联调']);
  assert.deepEqual(names('launch set plat'), ['smoke']);
  assert.deepEqual(names(''), ['订单联调', 'smoke']);
});

test('只有全部占用进程都能结束时才提供结束并启动，每个进程只结束一次', () => {
  const holder = (pid, can_end = true) => ({ pid, can_end });
  const free = [
    { port: 8080, holders: [holder(1), holder(2)] },
    { port: 8080, holders: [holder(1)] },
    { port: 9000, holders: [holder(1)] },
  ];
  assert.equal(canFreePorts(free), true);
  assert.deepEqual(portTargets(free), [
    { port: 8080, pid: 1 },
    { port: 8080, pid: 2 },
    { port: 9000, pid: 1 },
  ]);
  assert.equal(canFreePorts([...free, { port: 3306, holders: [holder(4, false)] }]), false);
});
