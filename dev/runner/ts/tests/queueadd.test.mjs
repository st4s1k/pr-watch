// queue-add's fold question (queueadd.ts propose, asked by runner/ts/tools/queue-propose.mjs after `prw-dev run queue-add` wrote the item): after
// an add, one session asks whether the new item folds with the items that share its files. The add itself runs in Rust now
// (board-window/tests/queueadd.rs). Run:
//   node --no-warnings --test runner/ts/tests/queueadd.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { propose } from '../queueadd.ts'

const TEXT = '**New thing.** *(S · behaviour)* Words.'
const proposing = (lines, answer, building = []) => {
  const w = { printed: [], asked: [], overlap: () => lines, building: (title) => building.includes(title),
    session: async (prompt) => (w.asked.push(prompt), answer), print: (line) => w.printed.push(line) }
  return w
}
const SAME = ['tools/other (Other thing.): dev/run-queue.sh', 'tools/mid (Middle thing.): dev/run-queue.sh']

test('an item that shares a file starts one session; a FOLD answer prints the fold command', async () => {
  const w = proposing(SAME, 'I read them.\nFOLD M new other · Folded things.')
  await propose(w, 'tools', 'new', TEXT)
  assert.equal(w.asked.length, 1)
  assert.match(w.asked[0], /other \(Other thing\.\); mid \(Middle thing\.\)/)
  assert.deepEqual(w.printed, ['Fold proposed: Folded things. with New thing.; Other thing.. Ask the maintainer yes or no. On a yes, ' +
    'run: run-queue.sh queuedir fold tools M "Folded things." new other'])
})

test('ALONE, no answer or a FOLD that names no item of the list prints queued alone', async () => {
  for (const answer of ['ALONE', '', 'FOLD M new nowhere · X.', 'FOLD M other mid · X.']) {
    const w = proposing(SAME, answer)
    await propose(w, 'tools', 'new', TEXT)
    assert.deepEqual(w.printed, ['queued alone'], answer)
  }
})

test('no overlap in the lane, only a building item, or another lane: no session', async () => {
  for (const [lines, building] of [[[], []], [['app/x (Other thing.): a.rs'], []], [['tools/other (Other thing.): a.rs'], ['Other thing.']],
    [['tools/other later (Other thing.): a.rs'], []]]) {
    const w = proposing(lines, 'ALONE', building)
    await propose(w, 'tools', 'new', TEXT)
    assert.deepEqual([w.asked.length, w.printed], [0, []])
  }
})
