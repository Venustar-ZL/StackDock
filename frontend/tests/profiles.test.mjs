import { test } from 'node:test';
import assert from 'node:assert/strict';
import { profileOptions, splitProfiles, toggleProfile } from '../src/utils/profiles.ts';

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
