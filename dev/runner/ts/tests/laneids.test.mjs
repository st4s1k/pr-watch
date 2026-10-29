// The move of the state files to the lane ids (runner/ts/laneids.mjs; the lanes table, part 2): a temp state/ in the old
// names becomes the ids, the tests job's files first so the two "tests" never meet. Run:
//   node --test runner/ts/tests/laneids.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { laneFile } from '../../../devboard/hooks/reader/lanestate.ts'
import { LANE_IDS } from '../../../devboard/hooks/reader/lanetable.ts'
import { pauseFile } from '../../../devboard/hooks/reader/watchlanes.ts'
import { moveLaneIds } from '../laneids.mjs'
import { tempDir } from './tempdir.mjs'
import { vipFile } from '../vip.ts'

const json = (path) => JSON.parse(readFileSync(path, 'utf8'))
const put = (s, files) => Object.entries(files).forEach(([name, text]) => {
  mkdirSync(join(s, name, '..'), { recursive: true })
  writeFileSync(join(s, name), typeof text === 'string' ? text : JSON.stringify(text))
})

test('the move gives every state file its id, the tests job\'s first', (t) => {
  const dir = tempDir(t, 'laneids')
  const s = join(dir, 'state')
  put(s, { 'PAUSED-tests': 'job', 'PAUSED-testfix': 'runner', 'PAUSED-queue': 'app',
    'lane-tests.json': { seen: 'job' }, 'lane-testfix.json': { seen: 'runner' }, 'lane-queue.json': { seen: 'app' },
    'vip-queue.json': ['a'], 'vip-testfix.json': ['b'], 'queue-turns.json': { queue: 2, testfix: 3, bugs: 1, tools: 4 },
    'sessions.json': { '': { source: 'api' }, testfix: { source: 'cloud' }, keepLogsDays: 9 },
    'plans/runner-a.md': 'a', 'plans/testfix-b.md': 'b', 'plans/tools-c.md': 'c' })
  assert.ok(moveLaneIds(dir) > 0)
  const read = (n) => readFileSync(join(s, n), 'utf8')
  assert.deepEqual([read('PAUSED-suite'), read('PAUSED-tests'), read('PAUSED-app')], ['job', 'runner', 'app'])
  assert.deepEqual([json(join(s, 'lane-suite.json')).seen, json(join(s, 'lane-tests.json')).seen, json(join(s, 'lane-app.json')).seen],
    ['job', 'runner', 'app'])
  assert.deepEqual([json(join(s, 'vip-app.json')), json(join(s, 'vip-tests.json'))], [['a'], ['b']])
  assert.deepEqual(json(join(s, 'queue-turns.json')), { app: 2, tests: 3, bugs: 1, tools: 4 })
  const sessions = json(join(s, 'sessions.json'))
  assert.deepEqual(Object.keys(sessions).sort(), ['app', 'bugs', 'keepLogsDays', 'rust', 'tests', 'tools'])   // each lane written whole
  assert.equal(sessions.tests.source, 'cloud')
  assert.equal(sessions.keepLogsDays, 9)
  assert.deepEqual(readdirSync(s).filter((n) => /^(PAUSED|lane|vip)-(queue|testfix)/.test(n)), [])
  assert.deepEqual(readdirSync(join(s, 'plans')).filter((n) => /^(runner|testfix)-/.test(n)), [])
  assert.ok(existsSync(join(s, LANE_IDS)))
  assert.equal(moveLaneIds(dir), 0)                  // a second run has nothing to move
})

test('an id already there wins over the old name', (t) => {
  const dir = tempDir(t, 'laneids')
  const s = join(dir, 'state')
  put(s, { 'PAUSED-app': 'new', 'PAUSED-queue': 'old' })
  moveLaneIds(dir)
  assert.deepEqual(readdirSync(s).filter((n) => n.startsWith('PAUSED')), ['PAUSED-app'])
  assert.equal(readFileSync(join(s, 'PAUSED-app'), 'utf8'), 'new')
})

test('names switch at the mark', () => {
  assert.equal(pauseFile('tests', false), 'PAUSED-tests')
  assert.deepEqual(['tests', 'testfix', 'queue'].map((l) => pauseFile(l)), ['PAUSED-suite', 'PAUSED-tests', 'PAUSED-app'])
  assert.deepEqual([laneFile('runner', false), laneFile('runner')], ['lane-queue.json', 'lane-app.json'])
  assert.deepEqual([vipFile('testfix', false), vipFile('testfix')], ['vip-testfix.json', 'vip-tests.json'])
})
