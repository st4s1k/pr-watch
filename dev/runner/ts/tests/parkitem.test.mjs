// An item parked on the tests runner's queue (runner/ts/parkitem.ts and parkitem.mjs, which were runner/park.py;
// dev/tests-work.md beside WORK.md in the park folder): it leaves that file, its text is kept in the parked folder, and
// the entry goes under WORK.md's "Waiting for the maintainer"; an item in WORK.md is parked as before; a copy left in
// the Bugs stays (its removal's); an item in neither fails, and with anyway waits with nothing leaving. Files in a
// temp folder. It was devboard/tests/test_park_tests.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { parkItem } from '../parkitem.mjs'
import { read, write } from './homekit.mjs'
import { tempDir } from './tempdir.mjs'

const WORK = '## Queue (in order)\n\n1. **A feature.** *(S · feature)* Stays.\n\n## Waiting for the maintainer\n\nNothing.\n\n' +
  '## Later\n'
const TESTS = '# Tests\n\n## Queue (in order)\n\n1. **tests.a.A.test_x fails on v1.** *(S · bug)* One.\n' +
  '2. **tests.b.B.test_y fails on v1.** *(S · bug)* Two.\n\n'

// The park folder: WORK.md (<work>) and dev/tests-work.md; park(<subject>, <anyway>) parks in it
function parkFolder(it, work = WORK) {
  const dir = tempDir(it, 'parkitem')
  write(join(dir, 'WORK.md'), work)
  write(join(dir, 'dev', 'tests-work.md'), TESTS)
  return {
    dir,
    park: (subject, anyway = false) => parkItem(join(dir, 'WORK.md'), subject, 'it fails', 'abc1234',
      join(dir, 'dev', 'parked'), anyway),
    work: () => read(join(dir, 'WORK.md')),
    tests: () => read(join(dir, 'dev', 'tests-work.md')),
  }
}

test('a tests item leaves its file, its text kept, and waits in WORK.md, put back where it came from', (it) => {
  const p = parkFolder(it)
  assert.equal(p.park('tests.a.A.test_x fails on v1.').name, 'tests.a.A.test_x fails on v1.')
  assert.ok(!p.tests().includes('test_x') && p.tests().includes('test_y'))
  assert.ok(p.work().includes('- **tests.a.A.test_x fails on v1.** Parked by the queue runner'), p.work())
  assert.ok(p.work().includes('A feature.'))         // the Queue stays
  assert.ok(p.work().includes('inbox/tests/'))
  assert.ok(existsSync(join(p.dir, 'dev', 'parked', 'tests-a-a-test-x-fails-on-v1.item')))
})

test('a WORK.md item is parked as before, the tests file stays', (it) => {
  const p = parkFolder(it)
  assert.ok(p.park('A feature.'))
  assert.equal(p.tests(), TESTS)
  assert.ok(!p.work().includes('1. **A feature.**'))
})

test('a copy left in the Bugs stays there: the tests file is looked in first', (it) => {
  const p = parkFolder(it, WORK.replace('## Waiting',
    '## Bugs (in order)\n\n1. **tests.a.A.test_x fails on v1.** *(S · bug)* Old copy.\n\n## Waiting'))
  assert.ok(p.park('tests.a.A.test_x fails on v1.'))
  assert.ok(!p.tests().includes('test_x'))
  assert.ok(p.work().includes('1. **tests.a.A.test_x fails on v1.** *(S · bug)* Old copy.'))   // its removal's
})

test('an item in neither fails; with anyway it waits with nothing leaving', (it) => {
  const p = parkFolder(it)
  assert.equal(p.park('Gone.'), null)
  assert.ok(p.park('Gone.', true))
  assert.equal(p.tests(), TESTS)
  assert.ok(p.work().includes('**Gone.**'))
})

test("a title given whole (the board's Park, no full stop) parks that item, not an earlier one it starts", (it) => {
  const p = parkFolder(it, WORK.replace('1. **A feature.**', "1. **Fix the board's scroll.** *(S · bug)* Longer.\n2. **Fix the board.**"))
  assert.equal(p.park('Fix the board').name, 'Fix the board.')
  assert.ok(p.work().includes("Fix the board's scroll.") && p.work().includes('- **Fix the board.** Parked by the queue runner'))
})
