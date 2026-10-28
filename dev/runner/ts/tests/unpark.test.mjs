// run-queue.sh unpark (runner/ts/tools/unpark.mjs) in made-up clones: a parked item's text goes back through queue-add
// into its lane's queue folder (its place by the queue rule), the tests' and the bugs' into their own; no remove file is
// written (it would drop the item just put back); a missing file is refused; a parked pair in dev/queue/parked/<lane>/
// goes back to its lane through queuedir. Nothing real is read or written. Run:
//   node --no-warnings --test runner/ts/tests/unpark.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { writePair } from '../item.mjs'
import { envOf, git } from './queuekit.mjs'
import { clone } from './queueaddkit.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
const FEATURE = '**Parked feature.** *(S · behaviour)* Words of it.\n'
const FAILING = '**tests.test_a.A.test_one fails on v1.2.3.** *(S · bug)* Found by the tests job.\n'

// run-queue.sh unpark <lane> <title> [file] in the clone; the file written into its folder first
function unpark(k, lane, title, text) {
  const args = [lane, title]
  if (text !== undefined) {
    const file = join(k.tmp, 'parked.item')
    writeFileSync(file, text)
    args.push(file)
  }
  return spawnSync(process.execPath, ['--no-warnings', CLI, 'unpark', ...args],
    { encoding: 'utf8', env: envOf(k.tools, { PR_WATCH_WORK: k.work }) })
}

const folder = (k, lane) => {
  const where = join(k.tools, 'queue', lane)
  return existsSync(where) ? readdirSync(where).sort() : []
}

test('unpark of an item file puts it in its lane\'s queue folder, never in the inbox; a missing file exits 1', (it) => {
  const k = clone(it)
  const ran = unpark(k, 'app', 'Parked feature.', FEATURE)
  assert.equal(ran.status, 0, ran.stderr)
  assert.deepEqual(folder(k, 'app'), ['parked-feature.json'])

  const tests = unpark(k, 'tests', 'tests.test_a.A.test_one fails on v1.2.3.', FAILING)
  assert.equal(tests.status, 0, tests.stderr)
  assert.deepEqual(folder(k, 'tests'), ['tests-test-a-a-test-one-fails-on-v1-2-3.json'])

  const bug = unpark(k, 'bugs', 'A parked bug.', '**A parked bug.** *(S · bug)* Words of it.\n')
  assert.equal(bug.status, 0, bug.stderr)
  assert.deepEqual(folder(k, 'bugs'), ['a-parked-bug.json'])
  assert.ok(!existsSync(join(k.tools, 'inbox')))    // no remove file: it would drop the item just put back

  const none = unpark(k, 'app', 'Gone.')
  assert.equal(none.status, 1)
  assert.match(none.stderr, /unpark: no item file to read/)
  const missing = spawnSync(process.execPath, ['--no-warnings', CLI, 'unpark', 'app', 'Gone.', join(k.tmp, 'nowhere.item')],
    { encoding: 'utf8', env: envOf(k.tools, { PR_WATCH_WORK: k.work }) })
  assert.equal(missing.status, 1)
  assert.match(missing.stderr, /unpark: no item file to read/)
})

test('a parked pair of the app lane goes back to app/ through queuedir', (it) => {
  const k = clone(it)
  const origin = join(k.tmp, 'origin.git')            // the queue branch is pushed there
  spawnSync('git', ['init', '-q', '--bare', '-b', 'main', origin])
  git(k.repo, 'remote', 'add', 'origin', origin)
  const root = join(k.tools, 'queue')
  const rel = writePair(root, 'parked', { id: 'parked-feature', title: 'Parked feature.', size: 'S', kind: 'behaviour', lane: 'app',
    content: ['items/parked-feature.md'], confirmed: [], waits: [], needs: [], steps: [],
    cut: { at: '2026-10-24 09:12', why: 'not now' } }, 'Words of it.\n')
  const ran = spawnSync(process.execPath, ['--no-warnings', CLI, 'unpark', 'app', 'Parked feature.', join(root, rel)],
    { encoding: 'utf8', env: envOf(k.tools, { PR_WATCH_WORK: k.work }) })
  assert.equal(ran.status, 0, ran.stderr)
  assert.ok(!existsSync(join(root, rel)))
  const back = JSON.parse(readFileSync(join(root, 'app', 'parked-feature.json'), 'utf8'))
  assert.equal(back.cut, undefined)
  assert.ok(!existsSync(join(k.tools, 'inbox')))    // not through the inbox
  assert.equal(git(join(root), 'log', '-1', '--format=%s'), 'unparked: Parked feature.')
})
