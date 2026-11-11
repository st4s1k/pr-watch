// The daily docs sweep (runner/ts/docsweep.ts) on a made-up world: started by the watchdog once a day in its own tmux
// session (held by a Pause, independent of the Features runner), every page once a week, marked as begun before its
// session, its record afresh, its two queue.log lines (even when the session did not finish), no session when nothing
// was released since the last sweep; its task names the pages, the releases and the one last line. The item it queues:
// board-window/tests/docsweep.rs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { DAY, DOCS_SWEEP, docsDay, docsLook, sweepPrompt, WEEK } from '../docsweep.ts'

// A made-up world: the seconds since the last sweep and the last of every page (null: never), the releases begin finds,
// the session's result; each step it took, in order
function world({ ago = null, allAgo = 2 * DAY, from = 'v1.2.0', upto = 'v1.3.1', result = 'READY docs' } = {}) {
  const w = {
    t: '/t', repo: '/r', steps: [],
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

test('now skips the day check', async () => {
  const w = world({ ago: 60 })
  assert.equal(await docsDay(w, true), true)
  assert.equal(w.steps[0], 'swept')
})

function lookWorld({ has = () => false, held = () => false, ago = null } = {}) {
  const w = {
    t: '/t', started: [], said: [],
    has, held,
    sweptAgo: () => ago,
    start: (name, cmd) => w.started.push([name, cmd]),
    say: (line) => w.said.push(line),
  }
  return w
}

test('docsLook starts it once a day', () => {
  const due = lookWorld({ ago: DAY + 60 })
  assert.equal(docsLook(due), true)
  assert.deepEqual(due.started, [[DOCS_SWEEP, '/t/run-queue.sh docsweep run']])
  assert.deepEqual(due.said, [`watchdog: started ${DOCS_SWEEP}`])
  const running = lookWorld({ has: (s) => s === DOCS_SWEEP, ago: null })
  assert.equal(docsLook(running), false)
  assert.deepEqual(running.started, [])
  const now = lookWorld({ ago: 60, held: () => true })
  assert.equal(docsLook(now, true), true)
  assert.deepEqual(now.started, [[DOCS_SWEEP, '/t/run-queue.sh docsweep run --now']])
})

test('a Pause holds it', () => {
  const w = lookWorld({ held: () => true, ago: null })
  assert.equal(docsLook(w), false)
  assert.deepEqual(w.started, [])
})

test('it starts with the Features runner stopped', () => {
  const w = lookWorld({ has: () => false, ago: null })
  assert.equal(docsLook(w), true)
  assert.deepEqual(w.started, [[DOCS_SWEEP, '/t/run-queue.sh docsweep run']])
})

test('a session that died a minute ago is not run again for a day', () => {
  const w = lookWorld({ has: () => false, ago: 60 })
  assert.equal(docsLook(w), false)
  assert.deepEqual(w.started, [])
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
