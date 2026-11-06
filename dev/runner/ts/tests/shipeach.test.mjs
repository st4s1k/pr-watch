// The tests runner's batch shipped (runner/ts/shipeach.ts, called by ship.ts) on a made-up world: each commit's item's
// tests run at the batch's head; a commit whose tests still fail is dropped from the push and its item parks alone, the
// rest push together; a batch of one is today's flow; every commit failing pushes nothing; a drop that does not rebase
// parks that fix alone. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/shipeach.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { aloneOf } from '../cargo.ts'
import { ship } from '../ship.ts'
import { shipKit } from './shipkit.mjs'

const TOP = 'top0'
const item = (n) => ({ title: `Item ${n}.`, text: `**Item ${n}.** *(S · bug)* Alone: \`${aloneOf(`t::a::test_${n}`)}\`.\nQueued: 2026-10-24 10:00` })
const QUEUE = [1, 2, 3].map(item)

function world(commits = [1, 2, 3]) {
  const w = shipKit()
  w.lane = 'testfix'
  w.files[TOP] = {}
  w.queues['c1^'] = QUEUE
  w.base = [{ sha: 'q1', subject: 'tests-work.md: queued x' }, ...commits.map((n) => ({ sha: `c${n}`, subject: `Item ${n}.` }))]
  return w
}
const pushes = (w) => w.steps.filter((s) => s.startsWith('push '))

test('of a batch of 3 where one still fails, 2 leave the queue and 1 parks', async () => {
  const w = world()
  w.failingTests = ['t::a::test_2']
  assert.equal(await ship(w, TOP, 'Item 1.'), 'shipped')
  assert.deepEqual(pushes(w), [`push ${TOP}'`])
  assert.ok(w.steps.includes(`rebase ${w.fix} ${TOP} onto c2^ from c2`))
  const parks = w.steps.filter((s) => s.startsWith('park.py'))
  assert.equal(parks.length, 1)
  assert.match(parks[0], /^park\.py Item 2\. · its tests still fail at the batch's head: t::a::test_2; log \/t\/sessions\/items-c2\.log · c2$/)
  assert.ok(w.steps.includes('refs/parked/first-item c2'))
})

test('a batch of one is today\'s flow: no item tests, pushed as it is', async () => {
  const w = world([1])
  assert.equal(await ship(w, TOP, 'Item 1.'), 'shipped')
  assert.deepEqual(pushes(w), [`push ${TOP}`])
  assert.ok(!w.steps.some((s) => s.startsWith('item tests')))
})

test('every commit failing: nothing is pushed, each item parks alone', async () => {
  const w = world()
  w.failingTests = ['t::a::test_1', 't::a::test_2', 't::a::test_3']
  assert.equal(await ship(w, TOP, 'Item 1.'), 'parked')
  assert.deepEqual(pushes(w), [])
  assert.equal(w.steps.filter((s) => s.startsWith('park.py')).length, 3)
})

test('a drop that does not rebase sends that fix back alone, the other two stay queued; a commit no item names parks the batch', async () => {
  const w = world()
  w.failingTests = ['t::a::test_2']
  w.rebases = [false]
  assert.equal(await ship(w, TOP, 'Item 1.'), 'retried')
  assert.deepEqual(pushes(w), [])
  assert.ok(!w.steps.some((s) => s.startsWith('park.py')))
  const retries = w.steps.filter((s) => s.startsWith('retry.py'))
  assert.equal(retries.length, 1)
  assert.match(retries[0], /^retry\.py Item 2\. · its tests still fail and the commit could not be dropped from the batch/)
  const named = world()
  named.base[3].subject = 'Renamed by the build.'
  assert.equal(await ship(named, TOP, 'Item 1.'), 'parked')
  assert.deepEqual(pushes(named), [])
  assert.ok(named.steps.some((s) => s.includes('no item of the queue names the commit "Renamed by the build."')))
})

test('a kept commit whose tests fail once the dropped one is gone: it goes back alone', async () => {
  const w = world()
  const dropped = () => w.steps.some((s) => s.startsWith('rebase'))
  w.itemTests = (tests) => tests.filter((t) => t === (dropped() ? 't::a::test_3' : 't::a::test_2'))
  assert.equal(await ship(w, TOP, 'Item 1.'), 'retried')
  assert.deepEqual(pushes(w), [])
  assert.ok(!w.steps.some((s) => s.startsWith('park.py')))
  const retries = w.steps.filter((s) => s.startsWith('retry.py'))
  assert.equal(retries.length, 1)
  assert.match(retries[0], /^retry\.py Item 3\. · its tests fail once Item 2\. is dropped/)
})

test('a Retry alone item alone whose tests still fail parks', async () => {
  const w = world([1])
  w.queues['c1^'] = [{ ...item(1), text: item(1).text.replace('\n', '\nRetry alone: no commit.\n') }]
  w.failingTests = ['t::a::test_1']
  assert.equal(await ship(w, TOP, 'Item 1.'), 'parked')
  assert.deepEqual(pushes(w), [])
  const parks = w.steps.filter((s) => s.startsWith('park.py'))
  assert.equal(parks.length, 1)
  assert.match(parks[0], /^park\.py Item 1\. · its tests still fail at the batch's head: t::a::test_1/)
  assert.ok(!w.steps.some((s) => s.startsWith('retry.py')))
  const pass = world([1])                           // the same, tests passing: it ships as a lone item does
  pass.queues['c1^'] = w.queues['c1^']
  assert.equal(await ship(pass, TOP, 'Item 1.'), 'shipped')
})

test('one item whose build made two commits is one item\'s flow, and a title without its period still matches', async () => {
  const w = world([1])
  w.base.push({ sha: 'c9', subject: 'A parse fix' })
  assert.equal(await ship(w, TOP, 'Item 1.'), 'shipped')
  assert.deepEqual(pushes(w), [`push ${TOP}`])
  const dotless = world()
  dotless.base[1].subject = 'Item 1'
  dotless.failingTests = ['t::a::test_1']
  assert.equal(await ship(dotless, TOP, 'Item 1.'), 'shipped')
  assert.deepEqual(pushes(dotless), [`push ${TOP}'`])
})

test('the other lanes are untouched: a feature batch is not looked at', async () => {
  const w = world()
  w.lane = ''
  assert.equal(await ship(w, TOP, 'Item 1.'), 'shipped')
  assert.deepEqual(pushes(w), [`push ${TOP}`])
})

test('a park note names the log with ~, not the home folder', async () => {
  const w = world()
  w.failingTests = ['t::a::test_2']
  w.itemsLog = (sha) => `/Users/someone/x/sessions/items-${sha}.log`
  await ship(w, TOP, 'Item 1.')
  assert.ok(w.steps.some((s) => s.includes('log ~/x/sessions/items-c2.log')))
  assert.ok(!w.steps.some((s) => s.startsWith('park') && s.includes('/Users/')))
})
