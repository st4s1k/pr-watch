// part-built: a fold's build says it finished part N, one queue.log line in the lane's style. Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/partbuilt.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { writePair } from '../item.mjs'
import { partBuilt } from '../partbuilt.ts'
import { queueClone } from './queuekit.mjs'

const world = (lines, parts) => {
  const w = { said: [], lines: () => lines, parts: () => parts, say: (l) => w.said.push(l), warn: () => {} }
  return w
}
const START = ['2026-11-05 10:00 start: Push words (while the item before is tested)']

test("a fold's part built is one line in the lane's style; no fold or a wrong N writes nothing", () => {
  const w = world(START, 3)
  assert.equal(partBuilt(w, '2', 'the notes'), 0)
  assert.deepEqual(w.said, ['  part 2 of 3 built: the notes'])
  for (const [n, words, parts, lines] of [['4', 'x', 3, START], ['x', 'x', 3, START], ['1', '', 3, START], ['1', 'x', 1, START],
    ['1', 'x', 3, []]]) {
    const v = world(lines, parts)
    assert.equal(partBuilt(v, n, words), 1)
    assert.deepEqual(v.said, [])
  }
})

// The command over a made-up clone: the lane's start: line is in yesterday's archived log, not in today's
test("a fold started in yesterday's archived log: part 3 said today is part 3 of 3 built", (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const root = join(k.tools, 'queue')
  const parts = ['items/p1.md', 'items/p2.md', 'items/p3.md']
  writePair(root, 'queued', { id: 'fold', title: 'Fold title.', size: 'L', kind: 'behaviour', lane: 'tools', content: parts,
    confirmed: [], waits: [], needs: [], steps: [] }, 'One.\n')
  parts.slice(1).forEach((p) => writeFileSync(join(root, p), 'More.\n'))
  assert.equal(k.run('queuedir', ['sync']).status, 0)
  const day = new Date(Date.now() - 86400000)
  const ymd = `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, '0')}-${String(day.getDate()).padStart(2, '0')}`
  mkdirSync(join(k.tools, 'state', 'archive'), { recursive: true })
  writeFileSync(join(k.tools, 'state', 'archive', `queue-${ymd}.log`), `${ymd} 22:00 [tools] start: Fold title.\n`)
  const ran = k.run('part-built', ['3', 'x'], k.tools, { LANE: 'tools' })
  assert.equal(ran.status, 0, ran.stderr)
  assert.match(k.log(), /part 3 of 3 built: x/)
})
