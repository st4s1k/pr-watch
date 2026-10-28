// run-queue.sh queue-unarchive (runner/ts/tools/queue-unarchive.mjs), the one-off that sorts dev/queue/archive/ in a
// made-up clone: a cut item parks with its old time and why, a replaced or merged one is removed, the folder is gone,
// a second run finds nothing. Run: node --test runner/ts/tests/queueunarchive.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { git, item, queueClone } from './queuekit.mjs'

const dropped = (title, why) => item(title).replace(/\n$/, '') + `\nDropped: 2026-10-23 10:00 · ${why}\n`

test('the archive is sorted: cut parked with its time and why, replaced or merged removed, archive/ gone, a second run says so', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const put = (lane, name, text) => {
    mkdirSync(join(k.tools, 'queue', 'archive', lane), { recursive: true })
    writeFileSync(join(k.tools, 'queue', 'archive', lane, name), text)
  }
  const why = 'dropped in the tools groom of 2026-10-23: board polish'
  put('tools', 'a.item', dropped('A.', why))
  put('app', 'b.item', dropped('B.', 'queued in the same commit: "X"'))
  const ran = k.run('queue-unarchive')
  assert.equal(ran.status, 0, ran.stderr)
  assert.match(ran.stdout, /^the archive sorted: 1 cut parked, 1 replaced or merged removed\n/)
  assert.match(ran.stdout, /^tools: 1 cut, 0 replaced or merged$/m)
  assert.match(ran.stdout, /^app: 0 cut, 1 replaced or merged$/m)
  assert.match(ran.stdout, /^parked: A\.$/m)
  const parked = JSON.parse(k.read(k.tools, 'queue', 'parked', 'tools', 'a.json'))
  assert.deepEqual(parked.cut, { at: '2026-10-23 10:00', why })
  assert.equal(k.read(k.tools, 'queue', 'items', 'a.md'), 'Words of A..\n')
  assert.deepEqual(k.folder('parked/app'), [])
  assert.ok(!existsSync(join(k.tools, 'queue', 'archive')))
  assert.match(git(k.origin, 'log', '-1', '--format=%s', 'queue'), /^queue: the archive sorted: 1 cut parked, 1 replaced or merged removed$/)
  assert.deepEqual(k.onOrigin('parked/tools'), ['a.json'])
  const again = k.run('queue-unarchive')
  assert.equal(again.status, 0)
  assert.match(again.stdout, /^already sorted/)
})
