// The three systems' daily run (runner/ts/systemsday.ts) on a made-up world: when main's head touched rust/ since the
// last daily run, a system that fails is one queue.log line (the dev board turns it into a notification: the window's
// tests/released.rs) and, with the switch on, one fix item in the Refactor lane, titled with the system and the sha;
// one that did not answer is a queue.log line and no item; a second run on the same sha asks and queues nothing; a
// run that died keeps no head, so the next day's runs again. The runs themselves: systems.test.mjs. The real world:
// systemsdayworld.test.mjs.
//   node --no-warnings --test runner/ts/tests/systemsday.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fixItem, QUEUE_FIX_ITEMS, systemsDay } from '../systemsday.ts'

const HEAD = 'a1b2c3d4e5f6a7b8'
const GREEN = { windows: 'success', linux: 'success', macos: 'success' }
const LOG = '/t/sessions/systems-a1b2c3d.log'

// A made-up world: main's head ('' none), the head the last daily run kept ('' none), the files changed since, each
// system's conclusion (or a function that throws), whether queue-add takes the item; what it ran, queued and said
function world({ head = HEAD, seen = '', files = ['crates/prw/src/main.rs'], answer = GREEN, refuse = false } = {}) {
  const w = {
    ran: [], added: [], said: [], kept: seen,
    head: () => head,
    seen: () => w.kept,
    see: (sha) => {
      w.kept = sha
    },
    now: () => new Date(2026, 9, 30, 4, 12),
    changed: () => files,
    systemsLog: (sha) => `/t/sessions/systems-${sha.slice(0, 7)}.log`,
    systems: (sha, log) => {
      w.ran.push([sha, log])
      return typeof answer === 'function' ? answer() : answer
    },
    add: (item, lane) => {
      w.added.push([item, lane])
      return refuse ? { ok: false, said: 'not queued: already queued as x' } : { ok: true, said: 'bugs place 1 of 2: after (top), before (end)' }
    },
    say: (line) => w.said.push(line),
  }
  return w
}

test('the fix items are off by default: the maintainer wants Mac first', () => {
  assert.equal(QUEUE_FIX_ITEMS, false)
})

test('a system that fails, the switch off (as it is): one line and nothing queued, the sha kept', () => {
  const w = world({ answer: { ...GREEN, windows: 'failure' } })
  systemsDay(w)
  assert.deepEqual(w.added, [])
  assert.deepEqual(w.said.filter((l) => /fails on/.test(l)), ['systems a1b2c3d: fails on windows'])
  assert.deepEqual(w.ran, [[HEAD, LOG]])
  assert.equal(w.kept, HEAD)
})

test('a system that fails, the switch on: one fix item in the Refactor lane, titled with the system and the sha', () => {
  const w = world({ answer: { ...GREEN, windows: 'failure' } })
  systemsDay(w, true)
  assert.equal(w.added.length, 1)
  const [item, lane] = w.added[0]
  assert.equal(lane, 'bugs')
  assert.equal(item.title, 'windows fails on a1b2c3d.')
  assert.equal(item.name, 'systems-windows-a1b2c3d')
  assert.match(item.text, /^\*\*windows fails on a1b2c3d\.\*\* \*\(S · bug\)\* /)
  assert.ok(item.text.includes('main\'s head a1b2c3d (2026-10-30 04:12)'))
  assert.ok(item.text.includes('dev/sessions/systems-a1b2c3d.log'))   // the clone's own path, not this Mac's
  assert.deepEqual(w.ran, [[HEAD, LOG]])
  assert.deepEqual(w.said.filter((l) => /fails on/.test(l)), ['systems a1b2c3d: fails on windows'])   // the one line, item or not
  assert.ok(w.said.includes('  windows: bugs place 1 of 2: after (top), before (end)'))
  assert.equal(w.kept, HEAD)
})

test('a system that did not answer: one line, no item, nothing more', () => {
  const w = world({ answer: { ...GREEN, linux: '' } })
  systemsDay(w)
  assert.deepEqual(w.added, [])
  assert.deepEqual(w.said.filter((l) => /no answer/.test(l)), [`systems a1b2c3d: no answer from linux (log ${LOG})`])
  assert.equal(w.kept, HEAD)
})

test('a second daily run on the same sha queues nothing, asks nothing and says nothing more', () => {
  const w = world({ answer: { ...GREEN, windows: 'failure' } })
  systemsDay(w, true)
  const said = w.said.length
  systemsDay(w, true)
  assert.equal(w.added.length, 1)
  assert.equal(w.ran.length, 1)
  assert.equal(w.said.length, said)
})

test('two systems fail: one line for the sha; with the switch on one item each, in the order of the systems', () => {
  const answer = { windows: 'failure', linux: 'failure', macos: 'success' }
  const off = world({ answer })
  systemsDay(off)
  assert.deepEqual([off.added, off.said.filter((l) => /fails on/.test(l))], [[], ['systems a1b2c3d: fails on windows, linux']])
  const on = world({ answer })
  systemsDay(on, true)
  assert.deepEqual(on.added.map(([item]) => item.name), ['systems-windows-a1b2c3d', 'systems-linux-a1b2c3d'])
})

test('one fails and another is silent: a line for each, and only the first can have an item', () => {
  const answer = { windows: 'failure', linux: '', macos: 'success' }
  const off = world({ answer })
  systemsDay(off)
  assert.deepEqual(off.added, [])
  assert.ok(off.said.includes('systems a1b2c3d: fails on windows'))
  assert.ok(off.said.includes(`systems a1b2c3d: no answer from linux (log ${LOG})`))
  const on = world({ answer })
  systemsDay(on, true)
  assert.deepEqual(on.added.map(([item]) => item.name), ['systems-windows-a1b2c3d'])
})

test('all three green: nothing queued; main moves on and the next sha is run again', () => {
  const w = world()
  systemsDay(w, true)
  assert.deepEqual([w.added, w.kept], [[], HEAD])
  assert.ok(w.said.includes('systems a1b2c3d: windows, linux, macos green'))
  const next = world({ seen: HEAD, head: 'f9e8d7c6b5a4f3e2', answer: { ...GREEN, macos: 'failure' } })
  systemsDay(next, true)
  assert.deepEqual(next.added.map(([item]) => item.name), ['systems-macos-f9e8d7c'])
})

test('main moved but nothing under crates/ changed since the last run: no run, no word; the head is kept', () => {
  const w = world({ seen: 'b0b0b0b0b0b0b0b0', files: ['bin/x.py', 'dev/README.md', 'tests/test_x.py'] })
  systemsDay(w)
  assert.deepEqual([w.ran, w.added, w.said], [[], [], []])
  assert.equal(w.kept, HEAD)
})

test('main did not move since the last run: nothing at all', () => {
  const w = world({ seen: HEAD })
  systemsDay(w)
  assert.deepEqual([w.ran, w.added, w.said], [[], [], []])
})

test('no head (origin/main could not be read): nothing at all, no head kept', () => {
  const w = world({ head: '' })
  systemsDay(w)
  assert.deepEqual([w.ran, w.added, w.said, w.kept], [[], [], [], ''])
})

test("an item queue-add refuses is said with its words; the head is kept (the next sha is the next try)", () => {
  const w = world({ answer: { ...GREEN, windows: 'failure' }, refuse: true })
  systemsDay(w, true)
  assert.ok(w.said.includes('  windows: not queued: already queued as x'))
  assert.equal(w.kept, HEAD)
})

test('a run that died keeps no head: the next day runs it again', () => {
  const w = world({
    answer: () => {
      throw new Error('gh is gone')
    },
  })
  assert.throws(() => systemsDay(w), /gh is gone/)
  assert.equal(w.kept, '')
  w.systems = () => GREEN
  systemsDay(w)
  assert.equal(w.kept, HEAD)
})

test('the item says plainly what to do, in sentences of 25 words at most, with no path from this Mac', () => {
  const item = fixItem('windows', HEAD, LOG, '2026-10-30 04:12')
  const prose = item.text.replace(/^\*\*.*?\*\* \*\([SMLX] · \w+\)\* /, '')    // its title and its tag are no sentence
  for (const s of prose.trim().split(/(?<=\.)\s+/)) assert.ok(s.split(/\s+/).length <= 25, s)
  assert.doesNotMatch(item.text, /\/t\/|\/Users\//)
  assert.match(item.text, /core adapter/)
  assert.match(item.text, /next daily run/)
})
