// run-queue.sh unpark (runner/ts/tools/unpark.mjs) in made-up clones: a parked app item goes back through the inbox (its
// place by the queue rule) and its Waiting entry is removed first; a tests item goes to the tests runner's inbox; a
// missing file is refused; a cut item's file in dev/queue/parked/<lane>/ goes back with no Waiting entry to remove.
// Nothing real is read or written. Run:
//   node --test runner/ts/tests/unpark.test.mjs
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

const inbox = (k, ...where) => {
  const folder = join(k.tools, 'inbox', ...where)
  return existsSync(folder) ? readdirSync(folder).filter((n) => /\.(item|txt)$/.test(n)).sort() : []
}

test('unpark of a features item writes inbox/NN-<slug>.item and inbox/remove-<slug>.txt with its title; a tests item goes to inbox/tests/; a missing file exits 1', (it) => {
  const k = clone(it)
  const ran = unpark(k, 'app', 'Parked feature.', FEATURE)
  assert.equal(ran.status, 0, ran.stderr)
  assert.deepEqual(inbox(k), ['01-parked-feature.item', 'remove-parked-feature.txt'])
  assert.equal(readFileSync(join(k.tools, 'inbox', 'remove-parked-feature.txt'), 'utf8').split('\n')[0], 'Parked feature.')
  assert.ok(readFileSync(join(k.tools, 'inbox', '01-parked-feature.item'), 'utf8').startsWith('**Parked feature.**'))

  const tests = unpark(k, 'tests', 'tests.test_a.A.test_one fails on v1.2.3.', FAILING)
  assert.equal(tests.status, 0, tests.stderr)
  assert.deepEqual(inbox(k, 'tests'), ['01-tests-test-a-a-test-one-fails-on-v1-2-3.item'])
  assert.deepEqual(inbox(k, 'bugs'), [])

  const bug = unpark(k, 'bugs', 'A parked bug.', '**A parked bug.** *(S · bug)* Words of it.\n')   // the bug runner's inbox, both
  assert.equal(bug.status, 0, bug.stderr)
  assert.deepEqual(inbox(k, 'bugs'), ['01-a-parked-bug.item', 'remove-a-parked-bug.txt'])
  assert.deepEqual(inbox(k), ['01-parked-feature.item', 'remove-parked-feature.txt', 'remove-tests-test-a-a-test-one-fails-on-v1-2-3.txt'])

  const none = unpark(k, 'app', 'Gone.')
  assert.equal(none.status, 1)
  assert.match(none.stderr, /unpark: no item file to read/)
  const missing = spawnSync(process.execPath, ['--no-warnings', CLI, 'unpark', 'app', 'Gone.', join(k.tmp, 'nowhere.item')],
    { encoding: 'utf8', env: envOf(k.tools, { PR_WATCH_WORK: k.work }) })
  assert.equal(missing.status, 1)
  assert.match(missing.stderr, /unpark: no item file to read/)
})

test("a cut app item's file in queue/parked/app goes back through queue-add without its Parked line; the file is gone, no removal is written", (it) => {
  const k = clone(it)
  const where = join(k.tools, 'queue', 'parked', 'app')
  mkdirSync(where, { recursive: true })
  const file = join(where, 'parked-feature.item')
  writeFileSync(file, FEATURE + 'Parked: 2026-10-24 09:12 · cut: not now\n')
  const ran = spawnSync(process.execPath, ['--no-warnings', CLI, 'unpark', 'app', 'Parked feature.', file],
    { encoding: 'utf8', env: envOf(k.tools, { PR_WATCH_WORK: k.work }) })
  assert.equal(ran.status, 0, ran.stderr)
  assert.deepEqual(inbox(k), ['01-parked-feature.item'])
  assert.ok(!readFileSync(join(k.tools, 'inbox', '01-parked-feature.item'), 'utf8').includes('Parked:'))
  assert.ok(!existsSync(file))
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
  assert.deepEqual(inbox(k), [])                    // not through the inbox
  assert.equal(git(join(root), 'log', '-1', '--format=%s'), 'unparked: Parked feature.')
})
