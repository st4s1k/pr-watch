// run-queue.sh inbox-take tool (runner/ts/tools/inbox-take.mjs): a lane's inbox goes into dev/queue/<lane>/: an .item file
// becomes a pair with its Queued line (stamped when it has none), a remove-*.txt file drops the folder item whose title
// starts so, the files used go to done/; the counts are said in queue.log and a count that differs removes what was
// written. Made-up clones with a bare origin (queuekit.mjs). Run:
//   node --no-warnings --test runner/ts/tests/inboxtake.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { item, queueClone } from './queuekit.mjs'

const TAKE = new URL('../tools/inbox-take.mjs', import.meta.url).href

// A clone and the inbox of <lane> (the app's is dev/inbox/) holding the made-up files <files>: name -> text
function taking(t, files, lane = 'app') {
  const k = queueClone(t)
  const inbox = lane === 'app' ? join(k.tools, 'inbox') : join(k.tools, 'inbox', lane)
  mkdirSync(inbox, { recursive: true })
  for (const [name, text] of Object.entries(files)) writeFileSync(join(inbox, name), text)
  return { ...k, inbox }
}
const said = (ran) => [ran.status, ran.stdout.trim()]

test('an inbox item becomes a pair with its Queued line, and its file goes to done/', (t) => {
  const k = taking(t, { '01-from-inbox.item': item('From the inbox.', 'S', 'docs', 'Queued: 2026-10-20 09:30\n') })
  assert.deepEqual(said(k.run('inbox-take', ['app'])), [0, 'took 1'])
  assert.deepEqual(k.folder('app'), ['from-the-inbox.json'])
  const at = JSON.parse(k.read(k.tools, 'queue', 'app', 'from-the-inbox.json'))
  assert.deepEqual([at.title, at.queued], ['From the inbox.', '2026-10-20 09:30'])
  assert.deepEqual(k.onOrigin('app'), ['from-the-inbox.json'])   // pushed on `queue`
  assert.ok(k.log().includes("inbox of the app's queue: 1 planned, 1 written"))
  assert.deepEqual(readdirSync(k.inbox), ['done'])
  assert.deepEqual(readdirSync(join(k.inbox, 'done')), ['01-from-inbox.item'])
})

test('an item with no Queued line is stamped from its file\'s time', (t) => {
  const k = taking(t, { '01-plain.item': item('Plain one.') }, 'bugs')
  assert.deepEqual(said(k.run('inbox-take', ['bugs'])), [0, 'took 1'])
  assert.match(JSON.parse(k.read(k.tools, 'queue', 'bugs', 'plain-one.json')).queued, /^\d{4}-\d\d-\d\d \d\d:\d\d$/)
})

test('a remove file drops the folder item whose title starts so, and its file goes to done/', (t) => {
  const k = taking(t, { '01-old-one.item': item('Old one.'), '02-keep-one.item': item('Keep one.') }, 'tests')
  assert.deepEqual(said(k.run('inbox-take', ['tests'])), [0, 'took 2'])
  writeFileSync(join(k.inbox, 'remove-old.txt'), 'Old one\n')
  assert.deepEqual(said(k.run('inbox-take', ['tests'])), [0, 'took 0'])
  assert.deepEqual(k.folder('tests'), ['keep-one.json'])
  assert.deepEqual(k.onOrigin('tests'), ['keep-one.json'])
  assert.deepEqual(readdirSync(join(k.inbox, 'done')).sort(), ['01-old-one.item', '02-keep-one.item', 'remove-old.txt'])
})

test('an item already in the folder is not written twice', (t) => {
  const k = taking(t, { '01-same.item': item('Same one.') })
  k.run('inbox-take', ['app'])
  writeFileSync(join(k.inbox, '02-same.item'), item('Same one.'))
  assert.deepEqual(said(k.run('inbox-take', ['app'])), [0, 'took 0'])
  assert.deepEqual(k.folder('app'), ['same-one.json'])
})

test('an empty inbox says "nothing to take"; a wrong lane is a usage error', (t) => {
  const k = taking(t, {})
  assert.deepEqual(said(k.run('inbox-take', ['app'])), [0, 'nothing to take'])
  assert.equal(k.run('inbox-take', ['tools']).status, 1)
  assert.equal(k.run('inbox-take', []).status, 1)
})

test('a count that differs removes what was written and leaves the inbox alone', (t) => {
  const k = taking(t, { '01-first.item': item('First.'), '02-second.item': item('Second.') })
  const lost = `import * as m from '${TAKE}'
import { unlinkSync } from 'node:fs'
q.ensure()
const lossy = (lane, name, text) => { const got = q.add(lane, name, text); unlinkSync(q.ROOT + '/' + lane + '/' + name + '.json'); return got }
console.log(JSON.stringify(m.take(lossy, 'app')))`
  assert.equal(k.node(lost), '[[],2]')              // one file lost on the way: the folder has 0 of 2
  assert.deepEqual(k.folder('app'), [])
  assert.deepEqual(readdirSync(join(k.tools, 'queue', 'items')), [])   // the .md files made are taken back too
  assert.ok(k.log().includes('the counts differ: nothing taken'))
  assert.deepEqual(readdirSync(k.inbox).sort(), ['01-first.item', '02-second.item'])
})

test('a remove file and an item that replaces it: the old one goes, the new one lands', (t) => {
  const k = taking(t, { '01-fix-card.item': item('Fix the card.') })
  k.run('inbox-take', ['app'])
  writeFileSync(join(k.inbox, 'remove-fix.txt'), 'Fix the card\n')
  writeFileSync(join(k.inbox, '02-fix-card-top.item'), item('Fix the card top.'))
  assert.deepEqual(said(k.run('inbox-take', ['app'])), [0, 'took 1'])
  assert.deepEqual(k.folder('app'), ['fix-the-card-top.json'])
})

test('a file that cannot be an item moves to done/ as .failed, said, and the others still land', (t) => {
  const k = taking(t, { '01-bad.item': 'No bold title here.\n', '02-good.item': item('Good one.') })
  assert.deepEqual(said(k.run('inbox-take', ['app'])), [0, 'took 1'])
  assert.deepEqual(k.folder('app'), ['good-one.json'])
  assert.deepEqual(readdirSync(join(k.inbox, 'done')).sort(), ['01-bad.item.failed', '02-good.item'])
  assert.ok(k.log().includes('not queued: 01-bad.item: '))
})
