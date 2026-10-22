// The WORK.md merge driver (runner/ts/workmdmerge.ts, nextline.ts; run-queue.sh workmd-merge): when the two runners'
// ships meet, each changed WORK.md's "## In progress", the feature runner its "Next:" line, the bug runner its
// "Next bug:" line. The merge keeps both new lines, with no clash. Both sides changing the same line or the rest of the
// section still goes to git merge-file (exit 1, its conflict marks in %A). Run by node's own test runner:
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { mergeWork } from '../workmdmerge.ts'
import { main } from '../tools/workmd-merge.mjs'
import { tempDir } from './tempdir.mjs'

const work = ({ feature = 'Next: A feature.', bug = 'Next bug: A bug.', note = '**Live install state:** on.' } = {}) =>
  `# Work\n\n## In progress\n\n${feature}\n${bug}\n\n${note}\n\n## Bugs (in order)\n\n1. **A bug.**\n`

test("the two runners' ships keep both new lines", () => {
  assert.equal(mergeWork(work(), work({ feature: 'Next: B feature.' }), work({ bug: 'Next bug: B bug.' })),
    work({ feature: 'Next: B feature.', bug: 'Next bug: B bug.' }))
})

test('a line one side adds comes in its place', () => {
  assert.equal(mergeWork(work({ bug: '' }), work({ feature: 'Next: B feature.', bug: '' }), work({ bug: 'Next bug: B bug.' })),
    work({ feature: 'Next: B feature.', bug: 'Next bug: B bug.' }))
})

test('the rest changed by one side comes too; a line one side drops stays dropped', () => {
  assert.equal(mergeWork(work(), work({ feature: 'Next: B feature.' }), work({ bug: 'Next bug: B bug.', note: 'Off.' })),
    work({ feature: 'Next: B feature.', bug: 'Next bug: B bug.', note: 'Off.' }))
  assert.equal(mergeWork(work(), work({ feature: 'Next: B feature.' }), work({ bug: '' })),
    work({ feature: 'Next: B feature.', bug: '' }))
})

test('both changing the same line or the rest is left to git merge-file', () => {
  assert.equal(mergeWork(work(), work({ feature: 'Next: B feature.' }), work({ feature: 'Next: C feature.' })), null)
  assert.equal(mergeWork(work(), work({ feature: 'Next: B feature.', note: 'Off.' }), work({ note: 'Paused.' })), null)
})

test('a section only one side changed or added comes from that side, after its neighbour', () => {
  const base = work()
  const ours = base.replace('## Bugs (in order)', '## Queue (in order)\n\n1. **Q.**\n\n## Bugs (in order)')
  const theirs = base + '\n## Later\n\n- x\n'
  assert.equal(mergeWork(base, ours, theirs), ours + '\n## Later\n\n- x\n')
})

test('the driver writes the merge into %A, or leaves git merge-file its conflict and exits 1', (t) => {
  const dir = tempDir(t, 'workmd')
  const run = (base, ours, theirs) => {
    const paths = ['base', 'ours', 'theirs'].map((n) => join(dir, n))
    ;[base, ours, theirs].forEach((text, i) => writeFileSync(paths[i], text))
    return [main(paths), readFileSync(paths[1], 'utf8')]
  }
  assert.deepEqual(run(work(), work({ feature: 'Next: B feature.' }), work({ bug: 'Next bug: B bug.' })),
    [0, work({ feature: 'Next: B feature.', bug: 'Next bug: B bug.' })])
  const [code, merged] = run(work(), work({ feature: 'Next: B feature.' }), work({ feature: 'Next: C feature.' }))
  assert.equal(code, 1)
  assert.match(merged, /<<<<<<</)
})
