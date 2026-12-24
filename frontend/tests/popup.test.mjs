import { test } from 'node:test';
import assert from 'node:assert/strict';
import { nextItem, placePopup } from '../src/utils/popup.ts';

const view = { width: 1000, height: 700 };
const field = (top) => ({ left: 100, right: 400, top, bottom: top + 34 });
const list = { width: 300, height: 240, maxHeight: 240 };

test('a list opens where it fits', () => {
  const low = placePopup(field(100), view, list);
  assert.deepEqual([low.top, low.bottom, low.maxHeight], [138, undefined, 240]);
  const high = placePopup(field(600), view, list);
  assert.deepEqual([high.top, high.bottom, high.maxHeight], [undefined, 104, 240]);
  // A short one stays below as long as there is room for it.
  assert.equal(placePopup(field(600), view, { ...list, height: 40 }).top, 638);
});

test('a list never leaves the window', () => {
  const tight = placePopup(field(80), { width: 1000, height: 200 }, list);
  assert.deepEqual([tight.top, tight.maxHeight], [118, 74]);
  const box = { left: 900, right: 990, top: 10, bottom: 40 };
  assert.equal(placePopup(box, view, list).left, 692);
  assert.equal(placePopup(box, view, { ...list, align: 'end' }).left, 690);
  assert.equal(placePopup({ ...box, left: 0, right: 90 }, view, { ...list, align: 'end' }).left, 8);
});

test('arrow keys go round the list', () => {
  assert.equal(nextItem('ArrowDown', -1, 3), 0);
  assert.equal(nextItem('ArrowDown', 2, 3), 0);
  assert.equal(nextItem('ArrowUp', 0, 3), 2);
  assert.equal(nextItem('End', 0, 3), 2);
  assert.equal(nextItem('Home', 2, 3), 0);
  assert.equal(nextItem('a', 0, 3), null);
  assert.equal(nextItem('ArrowDown', -1, 0), null);
});
