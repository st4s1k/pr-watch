// The daily docs sweep (runner/ts/docsweep.ts) on a made-up world: the feature runner only, once a day, every page once
// a week, marked as begun before its session, its record afresh, its two queue.log lines (even when the session did not
// finish), no session when nothing was released since the last sweep; its task names the pages, the releases and the
// one last line. The item it queues: docsitem.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { DAY, docsDay, sweepPrompt, WEEK } from '../docsweep.ts'

// A made-up world: the lane, the seconds since the last sweep and the last of every page (null: never), the releases
// begin finds, the session's result; each step it took, in order
function world({ lane = '', ago = null, allAgo = 2 * DAY, from = 'v1.2.0', upto = 'v1.3.1', result = 'READY docs' } = {}) {
  const w = {
    t: '/t', repo: '/r', lane, steps: [],
    sweptAgo: () => ago,
    allAgo: () => allAgo,
    swept: (all) => w.steps.push(all ? 'swept all' : 'swept'),
    begin: () => {
      w.steps.push('begin')
      return { from, upto }
    },
    queue: (finished) => {
      w.steps.push(finished ? 'queue' : 'queue unfinished')
      return '1 queued: README.md'
    },
    session: async (task, label) => {
      w.steps.push(`session ${label}`)
      w.task = task
      return { result, answer: '/t/sessions/x-docsweep.txt', limited: false, offline: false }
    },
    say: (line) => w.steps.push(`say ${line}`),
  }
  return w
}

test('a day after the last: marked first, its record afresh, one session on what the releases touched, then queued', async () => {
  const w = world({ ago: DAY + 60 })
  assert.equal(await docsDay(w), true)
  assert.deepEqual(w.steps, ['swept', 'begin', 'say docs sweep: the pages the releases after v1.2.0 touched',
    'session docsweep', 'queue', 'say docs sweep: 1 queued: README.md'])
  assert.equal(w.task, sweepPrompt('/t', '/r', false, { from: 'v1.2.0', upto: 'v1.3.1' }))
})

test('a session that did not finish: what it found is still queued and said, marked unfinished', async () => {
  for (const result of ['FAILED docs · no network', '']) {
    const w = world({ result })
    await docsDay(w)
    assert.deepEqual(w.steps.slice(-2), ['queue unfinished', 'say docs sweep: 1 queued: README.md'], result)
  }
})

test('once a day: a sweep 23 h ago does not run again, one 25 h ago does', async () => {
  const hours = 3600
  const within = world({ ago: 23 * hours })
  assert.equal(await docsDay(within), false)
  assert.deepEqual(within.steps, [])
  assert.equal(await docsDay(world({ ago: 25 * hours })), true)
})

test('every page once a week: never, or a week after the last of every page; else only what was touched', async () => {
  for (const allAgo of [null, WEEK, WEEK + 60]) {
    const w = world({ allAgo })
    await docsDay(w)
    assert.deepEqual(w.steps.slice(0, 3), ['swept all', 'begin', 'say docs sweep: the weekly read of every page'], String(allAgo))
    assert.match(w.task, /This is the weekly sweep: read every page below, whatever shipped\./)
  }
  const daily = world({ allAgo: WEEK - 60 })
  await docsDay(daily)
  assert.equal(daily.steps[0], 'swept')
  assert.doesNotMatch(daily.task, /weekly/)
})

test('no last sweep to start from: every page, though the weekly one was recent', async () => {
  const w = world({ from: '' })
  await docsDay(w)
  assert.equal(w.steps[0], 'swept')
  assert.match(w.task, /This is the weekly sweep/)
})

test('nothing released since the last sweep: no session, nothing queued, said', async () => {
  const w = world({ from: 'v1.3.1', upto: 'v1.3.1' })
  assert.equal(await docsDay(w), true)
  assert.deepEqual(w.steps, ['swept', 'begin', 'say docs sweep: nothing released since v1.3.1'])
})

test('the bug runner and the tools runner never sweep', async () => {
  for (const lane of ['bugs', 'tools']) {
    const w = world({ lane })
    assert.equal(await docsDay(w), false)
    assert.deepEqual(w.steps, [])
  }
})

test("the sweep's task names the releases, the pages, how to note a drift and a picture, and the one last line", () => {
  const task = sweepPrompt('/t', '/r', false, { from: 'v1.2.0', upto: 'v1.3.1' })
  assert.match(task, /the releases after v1\.2\.0 up to v1\.3\.1, CHANGELOG\.md's sections above "## v1\.2\.0"/)
  assert.match(task, /git -C \/r log --oneline v1\.2\.0\.\.origin\/main/)
  for (const page of ['README.md', 'docs/', 'tourchapters.js', 'How it works', 'plugins/ticketboard/README.md'])
    assert.ok(task.includes(page), page)
  assert.ok(!task.includes('dev/devboard/README.md') && !task.includes('dev/specs/cardtop'))   // only the named dev pages
  assert.ok(task.includes('dev/specs/devboard.md') && task.includes('dev/runner/charter.md'))
  assert.match(task, /\/t\/run-queue\.sh docsweep drift <page> "<what it still says, a few words>" "<what is true now/)
  assert.match(task, /\/t\/run-queue\.sh docsweep picture <page> /)
  assert.match(task, /never edit a file, commit, push or queue/)
  assert.match(task, /End with exactly one last line: READY docs, or FAILED docs · <why>\.$/)
})
