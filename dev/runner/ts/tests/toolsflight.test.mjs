// The tools item in flight's writer (run-queue.sh tools-flight, runner/ts/toolsflight.ts): an item named by its start
// takes its title, size and kind from the queue folder's files, each stage keeps when it began, who builds it is kept, a link and a
// failed check only by the call that names them. The board's reading of it: devboard/tests/reader-tools.test.ts.
// Made-up item texts and files in a temp folder. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { findItem } from '../toolsflight.ts'
import { tempDir } from './tempdir.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
const ITEMS = ['**The item being built.** *(M · feature)* Text.\nMore text.\n', '**A small one.** *(S · polish)* Text.\n']

// The tool on a record of the test's own: its exit status; the record after it (null: none)
function flight(it, name = 'state/tools-flight.json') {
  const path = join(tempDir(it, 'toolsflight'), name)
  const run = (...args) => spawnSync(process.execPath, ['--no-warnings', CLI, 'tools-flight', ...args, '--to', path],
    { encoding: 'utf8' }).status
  return { path, run, record: () => (existsSync(path) ? JSON.parse(readFileSync(path, 'utf8')) : null) }
}

test("an item named by its start takes its title, size and kind from the queue folder's files", () => {
  assert.deepEqual(findItem('A small', ITEMS), ['A small one.', 'S', 'polish'])
  assert.deepEqual(findItem('The item being built...', ITEMS), ['The item being built.', 'M', 'feature'])
  assert.deepEqual(findItem('A small one.', ['**A small one. Part 2.** *(L · bug)* x\n', ...ITEMS]), ['A small one.', 'S', 'polish'])   // the whole title first
  assert.deepEqual(findItem('Not there', ITEMS), ['Not there', '', ''])
  assert.deepEqual(findItem('Done before', []), ['Done before', '', ''])           // no file: the start itself
})

test('each stage keeps when it began, and the file is written whole', (it) => {
  const { path, run, record } = flight(it)
  assert.equal(run('check'), 1)                                            // no item yet
  assert.equal(run('build', '--item', 'Something new', '--branch', 'b1'), 0)
  const first = record()
  assert.deepEqual([first.item, first.stage, first.branch, first.by], ['Something new', 'build', 'b1', 'runner'])
  assert.match(first.since, /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d[+-]\d\d:\d\d$/)
  run('check', '--note', 'tests')
  run('check', '--note', 'the type check')                                // the same stage: the same start
  const second = record()
  assert.deepEqual(Object.keys(second.at).sort(), ['build', 'check'])
  assert.equal(second.at.build, first.since)
  assert.deepEqual([second.since, second.note, second.branch], [second.at.check, 'the type check', 'b1'])
  assert.deepEqual(readdirSync(join(path, '..')), ['tools-flight.json'])   // no temp file left
  run('build', '--item', 'Another one')                                   // a new item starts afresh
  assert.deepEqual(Object.keys(record().at), ['build'])
  assert.equal(run('nope'), 1)
})

test('who builds it is kept, a stage moves only from the one named, and clear ends it', (it) => {
  const { run, record } = flight(it, 'tools-flight.json')
  run('build', '--item', 'By hand', '--by', 'hand')
  run('check')
  assert.equal(record().by, 'hand')                                       // kept from stage to stage
  run('build', '--item', "The runner's")
  assert.equal(record().by, 'runner')                                     // a new item: the tools runner's
  assert.equal(run('done', '--if', 'live'), 0)
  assert.equal(record().stage, 'build')                                   // not at live: no move
  run('live')
  run('done', '--if', 'live', '--note', 'the runners restarted on it')
  assert.deepEqual([record().stage, record().note], ['done', 'the runners restarted on it'])
  assert.equal(run('clear'), 0)
  assert.equal(record(), null)
  assert.equal(run('clear'), 0)                                           // nothing to clear: fine
})

test('a link and a failed check are kept only by the call that names them', (it) => {
  const { run, record } = flight(it, 'tools-flight.json')
  run('build', '--item', 'In the cloud')
  assert.equal(record().link, '')
  run('build', '--note', 'building in the cloud', '--link', 'https://claude.ai/code/session_01abc')
  assert.deepEqual([record().note, record().link], ['building in the cloud', 'https://claude.ai/code/session_01abc'])
  run('check', '--note', 'a fix session', '--failed', 'tests')
  assert.equal(record().link, '')                                         // the next stage: no cloud session
  assert.equal(record().failed.what, 'tests')
  assert.match(record().failed.at, /^\d{4}-\d\d-\d\dT/)
  run('check', '--note', "the runner's own check")
  assert.equal('failed' in record(), false)                               // the fix passed: back to checking
})
