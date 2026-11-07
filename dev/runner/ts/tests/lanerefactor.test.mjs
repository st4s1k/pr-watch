// The move of the Rust lane's state to the Refactor lane's names (runner/ts/lanerefactor.mjs): a temp state/ in the old names
// takes the new ones, once. Run:
//   node --test runner/ts/tests/lanerefactor.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { LANE_REFACTOR, moveToRefactor } from '../lanerefactor.mjs'
import { tempDir } from './tempdir.mjs'

const json = (path) => JSON.parse(readFileSync(path, 'utf8'))
const put = (s, files) => Object.entries(files).forEach(([name, text]) => {
  mkdirSync(join(s, name, '..'), { recursive: true })
  writeFileSync(join(s, name), typeof text === 'string' ? text : JSON.stringify(text))
})

test('the Rust lane\'s files and keys take the Refactor lane\'s names, once', (t) => {
  const dir = tempDir(t, 'refactor')
  const s = join(dir, 'state')
  put(s, { 'lane-rust.json': { seen: 'a' }, 'lane-rust2.json': { seen: 'b' }, 'queue-seen-rust.json': ['x'], 'builders-rust.json': { 1: 'y' },
    '.rust-idle': '', 'vip-bugs.json': ['keep'], 'plans/rust-a.md': 'p', 'plans/bugs-b.md': 'q',
    'holds.json': { paused: { rust: '2026-11-08T00:32:37', tools: 't' }, stopped: {}, waiting: { rust: 'gate', app: 'gate' } },
    'queue-turns.json': { bugs: 0, rust: 1, app: 2 }, 'sessions.json': { rust: { builders: 1 }, bugs: { source: 'api' }, keepLogsDays: 9 } })
  assert.ok(moveToRefactor(dir) > 0)
  assert.deepEqual([json(join(s, 'lane-refactor.json')).seen, json(join(s, 'lane-refactor2.json')).seen], ['a', 'b'])
  assert.deepEqual(json(join(s, 'queue-seen-refactor.json')), ['x'])
  assert.ok(existsSync(join(s, 'builders-refactor.json')) && existsSync(join(s, '.refactor-idle')) && existsSync(join(s, 'plans', 'refactor-a.md')))
  assert.deepEqual(readdirSync(s).filter((n) => /rust/.test(n)), [])
  assert.deepEqual(readdirSync(join(s, 'plans')).sort(), ['bugs-b.md', 'refactor-a.md'])
  assert.deepEqual(json(join(s, 'holds.json')).paused, { tools: 't', refactor: '2026-11-08T00:32:37' })   // its pause is kept
  assert.deepEqual(json(join(s, 'holds.json')).waiting, { app: 'gate', refactor: 'gate' })
  assert.deepEqual(json(join(s, 'queue-turns.json')), { bugs: 0, app: 2, refactor: 1 })
  const sessions = json(join(s, 'sessions.json'))
  assert.deepEqual([sessions.refactor, sessions.rust, sessions.keepLogsDays], [{ builders: 1 }, undefined, 9])
  assert.ok(existsSync(join(s, LANE_REFACTOR)))
  assert.equal(moveToRefactor(dir), 0)                // a second run has nothing to move
})

test('a name the new code wrote already wins over the old one', (t) => {
  const dir = tempDir(t, 'refactor')
  const s = join(dir, 'state')
  put(s, { 'lane-refactor.json': { seen: 'new' }, 'lane-rust.json': { seen: 'old' }, 'queue-turns.json': { refactor: 5, rust: 1 } })
  moveToRefactor(dir)
  assert.equal(json(join(s, 'lane-refactor.json')).seen, 'new')
  assert.equal(json(join(s, 'queue-turns.json')).refactor, 5)
})
