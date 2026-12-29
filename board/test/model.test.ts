import assert from 'node:assert/strict';
import { test } from 'node:test';
import { sameSelection } from '../src/model.ts';

test('two selections of the same thing are the same', () => {
  assert.equal(sameSelection({ kind: 'file', path: 'a.py' }, { kind: 'file', path: 'a.py' }), true);
  assert.equal(sameSelection({ kind: 'module', id: 'a' }, { kind: 'pin', id: 'a' }), false);
  assert.equal(sameSelection(null, null), true);
  assert.equal(sameSelection(null, { kind: 'pin', id: 'a' }), false);
});
