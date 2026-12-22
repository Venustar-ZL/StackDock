import { test } from 'node:test';
import assert from 'node:assert/strict';
import { downloadPercent, plainNotes } from '../src/utils/update.ts';

test('download progress needs a known size and never passes 100', () => {
  const at = (downloaded, total) => downloadPercent({ phase: 'downloading', downloaded, total });
  assert.equal(at(5, null), null);
  assert.equal(at(0, 200), 0);
  assert.equal(at(199, 200), 99);
  assert.equal(at(300, 200), 100);
});

test('release notes read as plain text', () => {
  assert.equal(
    plainNotes('### 升级\n- 修复 `web`（[#3](https://example.com/3)）\n- **`a_*.exe`**：2 * 3'),
    '升级\n• 修复 web（#3）\n• a_*.exe：2 * 3',
  );
});
