import { test } from 'node:test';
import assert from 'node:assert/strict';
import { portForProfile, profileOptions, splitProfiles, toggleProfile } from '../src/utils/profiles.ts';

test('profiles are added and removed without touching the others', () => {
  assert.equal(toggleProfile('', 'dev'), 'dev');
  assert.equal(toggleProfile('dev, local', 'test'), 'dev,local,test');
  assert.equal(toggleProfile('dev, local', 'dev'), 'local');
  assert.equal(toggleProfile('dev', 'dev'), '');
  assert.deepEqual(splitProfiles(' dev,,dev , local'), ['dev', 'local']);
});

test('a typed profile stays selectable next to the ones found in the project', () => {
  assert.deepEqual(profileOptions(['dev', 'test'], 'test,mine'), ['dev', 'test', 'mine']);
});

test('the expected port follows the profile unless the user chose another one', () => {
  const found = { active: ['dev'], ports: { dev: 8081, prod: 8082 }, port: 8080 };
  assert.equal(portForProfile(found, 'prod', 8081), 8082);
  assert.equal(portForProfile(found, 'prod,dev', 8082), 8081);
  // `test` sets no port, and without a choice the project's own profile counts.
  assert.equal(portForProfile(found, 'test', 8082), 8080);
  assert.equal(portForProfile(found, '', 8082), 8081);
  assert.equal(portForProfile(found, 'prod', 9000), 9000);
  assert.equal(portForProfile(found, 'prod', null), null);
  assert.equal(portForProfile({ active: [], ports: { prod: 80 }, port: null }, 'dev', 80), 80);
  assert.equal(portForProfile({ active: [], ports: {}, port: null }, 'dev', 8080), 8080);
});
