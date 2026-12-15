import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pipelineFiles, pipelineRoles, pipelinesOf, sameSelection } from '../src/model.ts';
import type { PipelineRow } from '../src/types.ts';

function pipeline(over: Partial<PipelineRow> = {}): PipelineRow {
  return {
    id: 'matching',
    label: 'Email matching',
    input: 'mail',
    asks: [{ pin: 'model', files: ['app/services/extractor.py'] }],
    stages: [{ id: 'extractor', file: 'app/services/extractor.py', meta: {} }, { id: 'resolver', file: 'app/services/resolver.py', meta: {} }],
    runner: 'app/services/matching.py',
    files: { improvable: ['app/repos/matching_repo.py'], fixed: ['app/types/matching.py'], guide: ['docs/matching.md'] },
    missing: [],
    meta: {},
    ...over,
  };
}

test('a pipeline\'s files are its stages, its runner and every file under a role its project named', () => {
  assert.deepEqual([...pipelineFiles(pipeline())], [
    ['app/repos/matching_repo.py', 'improvable'],
    ['app/types/matching.py', 'fixed'],
    ['docs/matching.md', 'guide'],
    ['app/services/matching.py', 'runner'],
    ['app/services/extractor.py', 'stage'],
    ['app/services/resolver.py', 'stage'],
  ]);
});

test('a file that is a stage and also listed under a role is a stage', () => {
  const files = pipelineFiles(pipeline({ files: { fixed: ['app/services/resolver.py'] } }));
  assert.equal(files.get('app/services/resolver.py'), 'stage');
});

test('a role is said by the name the project gave it', () => {
  const pipelines = [pipeline()];
  const said = (path: string) => pipelineRoles(pipelines, path).map((r) => r.text);
  assert.deepEqual(said('app/repos/matching_repo.py'), ['Improvable in Email matching']);
  assert.deepEqual(said('docs/matching.md'), ['Guide in Email matching']);
  assert.deepEqual(said('app/services/resolver.py'), ['Stage 2 of 2 in Email matching']);
  assert.deepEqual(said('app/services/matching.py'), ['Runs the stages of Email matching']);
  assert.deepEqual(said('app/other.py'), []);
});

test('a role a project happens to call stage or runner is still only a role', () => {
  const pipelines = [pipeline({ runner: null, files: { stage: ['app/a.py'], runner: ['app/b.py'] } })];
  assert.deepEqual(pipelineRoles(pipelines, 'app/a.py').map((r) => r.text), ['Stage in Email matching']);
  assert.deepEqual(pipelineRoles(pipelines, 'app/b.py').map((r) => r.text), ['Runner in Email matching']);
});

test('a file can be something to several pipelines', () => {
  const pipelines = [pipeline(), pipeline({ id: 'routing', label: 'Routing', stages: [], runner: null, files: { fixed: ['app/types/matching.py'] } })];
  assert.deepEqual(pipelineRoles(pipelines, 'app/types/matching.py').map((r) => r.text), ['Fixed in Email matching', 'Fixed in Routing']);
});

test('a pin is part of the pipelines it feeds and of those that ask it', () => {
  const pipelines = [pipeline(), pipeline({ id: 'routing', input: 'queue', asks: [] })];
  assert.deepEqual(pipelinesOf(pipelines, 'mail').map((p) => p.id), ['matching']);
  assert.deepEqual(pipelinesOf(pipelines, 'model').map((p) => p.id), ['matching']);
  assert.deepEqual(pipelinesOf(pipelines, 'queue').map((p) => p.id), ['routing']);
  assert.deepEqual(pipelinesOf(pipelines, 'browser'), []);
});

test('two selections of the same thing are the same', () => {
  assert.equal(sameSelection({ kind: 'file', path: 'a.py' }, { kind: 'file', path: 'a.py' }), true);
  assert.equal(sameSelection({ kind: 'module', id: 'a' }, { kind: 'pin', id: 'a' }), false);
  assert.equal(sameSelection(null, null), true);
  assert.equal(sameSelection(null, { kind: 'pin', id: 'a' }), false);
});
