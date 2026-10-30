// The move of the old hold files to holds.json and the lane marks (runner/ts/holdmove.mjs), on a copy of state/ in a temp
// folder: every old file is read in and goes, a "pause here" file becomes the lane's mark, run twice it is run once.
//   node --no-warnings --test runner/ts/tests/holdmove.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { holdsRead } from '../../../devboard/hooks/reader/holds.ts'
import { markIn } from '../../../devboard/hooks/reader/lanestate.ts'
import { moveHolds } from '../holdmove.mjs'
import { tempDir } from './tempdir.mjs'

const OLD = { PAUSED: '2026-10-27T09:00:00\n', 'PAUSED-bugs': '2026-10-27T09:30:00\n', 'PAUSED-suite': '', STOP: '', 'STOP-tools': '',
  '.off-pr-watch-errors': '', '.off-pr-watch-watchdog': '', 'PAUSE-AT-bugs': 'a bug title\n', 'PAUSE-AT-queue': 'an item\n', '.lane-ids': 'x\n' }

function world(it) {
  const t = tempDir(it, 'holdmove')
  const s = join(t, 'state')
  mkdirSync(s)
  for (const [name, text] of Object.entries(OLD)) writeFileSync(join(s, name), text)
  return { t, s }
}

test('every old hold file moves into holds.json and the lane marks, then goes', (it) => {
  const { t, s } = world(it)
  assert.equal(moveHolds(t), 7 + 2)
  const { holds } = holdsRead((name) => (existsSync(join(s, name)) ? readFileSync(join(s, name), 'utf8') : null))
  assert.deepEqual(holds.paused, { all: '2026-10-27T09:00:00', bugs: '2026-10-27T09:30:00', suite: '' })
  assert.deepEqual(Object.keys(holds.stopped).sort(), ['app', 'tools'])
  assert.deepEqual(Object.keys(holds.waiting).sort(), ['errors', 'watchdog'])
  assert.equal(markIn(readFileSync(join(s, 'lane-bugs.json'), 'utf8'), 'pause-here'), 'a bug title')
  assert.equal(markIn(readFileSync(join(s, 'lane-app.json'), 'utf8'), 'pause-here'), 'an item')
  assert.deepEqual(readdirSync(s).filter((n) => /^(PAUSE|STOP|\.off)/.test(n)), [])
})

test('run twice it is run once; with nothing old there is nothing to move', (it) => {
  const { t, s } = world(it)
  moveHolds(t)
  const after = readFileSync(join(s, 'holds.json'), 'utf8')
  assert.equal(moveHolds(t), 0)
  assert.equal(readFileSync(join(s, 'holds.json'), 'utf8'), after)
})

test('holds.json says the last word over an old file', (it) => {
  const { t, s } = world(it)
  writeFileSync(join(s, 'holds.json'), JSON.stringify({ paused: { bugs: 'newer' } }))
  moveHolds(t)
  assert.equal(holdsRead((name) => (existsSync(join(s, name)) ? readFileSync(join(s, name), 'utf8') : null)).holds.paused.bugs, 'newer')
})
