// The groom after an add (runner/ts/groom.ts) on a made-up world with its wants and lock in memory: one session per
// add (two adds in one call, one session), none when nothing is wanted or the lock is held (the wants kept), one more
// for an add made during the session, never two at once; its record afresh and its two queue.log lines even when the
// session did not finish; the task of each scope names its own lists. The tool groom itself (its turns, drops and
// record): board-window/tests/groom.rs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { groomOn, groomPrompt, startedBy, sweepOn } from '../groom.ts'

// A made-up world: its scope, the wants kept, the lock, the session's result; each step it took, in order. during: a
// function the session calls (an add made meanwhile)
function world({ scope = 'queues', result = 'READY groom', locked = false, during = null, cut = {}, clean = false, sweep = null,
  summary = '1 dropped: Old (tools: shipped in abc1234)', told = { status: 'sent', why: '' } } = {}) {
  const w = {
    t: '/t', repo: '/r', scope, steps: [], wants: [], locked, running: 0, tasks: [], told: [],
    want: (lines) => w.wants.push(...lines),
    wanted: () => [...w.wants],
    take: () => w.wants.splice(0),
    lock: () => (w.locked ? false : (w.locked = true)),
    unlock: () => {
      w.locked = false
    },
    clean: (titles) => {
      w.asked = titles
      return clean
    },
    sweepTask: () => {
      w.steps.push('sweepTask')
      return sweep
    },
    groomed: () => w.steps.push('groomed'),
    begin: () => w.steps.push('begin'),
    summary: () => summary,
    tell: (line) => {
      w.told.push(line)
      return told
    },
    session: async (task, label) => {
      w.running++
      assert.equal(w.running, 1, 'two sessions at once')
      w.steps.push(`session ${label}`)
      w.tasks.push(task)
      during?.(w)
      await Promise.resolve()
      w.running--
      return { result, answer: '/t/sessions/x-groom.txt', limited: false, offline: false, ...cut }
    },
    say: (line) => w.steps.push(`say ${line}`),
  }
  return w
}

test('one add to Bugs: one session, its record afresh, what started it and what it did said', async () => {
  const w = world()
  assert.equal(await groomOn(w, 'Bugs', ['A bug.']), 1)
  assert.deepEqual(w.steps, ['groomed', 'begin', 'say groom: 1 added to Bugs', 'session groom',
    'say groom: 1 dropped: Old (tools: shipped in abc1234)'])
  assert.equal(w.tasks[0], groomPrompt('/t', '/r', 'queues', ['A bug.']))
  assert.deepEqual(w.wants, [])
  assert.equal(w.locked, false)
})

test('two adds in one call: one session naming both', async () => {
  const w = world()
  assert.equal(await groomOn(w, 'Queue', ['One.', 'Two.']), 1)
  assert.ok(w.steps.includes('say groom: 2 added to the Queue'))
  assert.match(w.tasks[0], /New: "One\."; "Two\."\./)
})

test('nothing added and nothing wanted: no session, no lock kept', async () => {
  const w = world()
  assert.equal(await groomOn(w, 'Bugs', []), 0)
  assert.deepEqual(w.steps, [])
  assert.equal(w.locked, false)
})

test('nothing added but something wanted before: that runs', async () => {
  const w = world()
  w.wants.push('Queue\tLeft by the other runner.')
  assert.equal(await groomOn(w, 'Bugs', []), 1)
  assert.ok(w.steps.includes('say groom: 1 added to the Queue'))
})

test('the lock held: no session, the wants kept for the holder', async () => {
  const w = world({ locked: true })
  assert.equal(await groomOn(w, 'Bugs', ['A bug.']), 0)
  assert.deepEqual(w.steps, [])
  assert.deepEqual(w.wants, ['Bugs\tA bug.'])
  assert.equal(w.locked, true)
})

test('an add made during the session: one more session after it, never two at once', async () => {
  let once = true
  const w = world({ during: (x) => {
    if (once) x.want(['Bugs\tMeanwhile.'])
    once = false
  } })
  assert.equal(await groomOn(w, 'Queue', ['First.']), 2)
  assert.equal(w.steps.filter((s) => s === 'session groom').length, 2)
  assert.ok(w.steps.includes('say groom: 1 added to Bugs'))
  assert.match(w.tasks[1], /New: "Meanwhile\."\./)
  assert.deepEqual(w.wants, [])
})

test('a groom session that did not finish: what it did is still said, the lock let go', async () => {
  const w = world({ result: 'FAILED groom · no network' })
  await groomOn(w, 'Bugs', ['A bug.'])
  assert.deepEqual(w.steps.slice(-1), ['say groom: 1 dropped: Old (tools: shipped in abc1234)'])
  assert.equal(w.locked, false)
})

test('a session cut by the usage limit or the network: its lines wanted again, the lock let go, no loop', async () => {
  for (const cut of [{ limited: true }, { offline: true }]) {
    const w = world({ cut })
    assert.equal(await groomOn(w, 'Bugs', ['A bug.']), 0)
    assert.equal(w.steps.filter((s) => s === 'session groom').length, 1)
    assert.deepEqual(w.wants, ['Bugs\tA bug.'])
    assert.equal(w.locked, false)
  }
})

test('a session that throws: the lock let go', async () => {
  const w = world({ during: () => {
    throw new Error('boom')
  } })
  await assert.rejects(groomOn(w, 'Bugs', ['A bug.']), /boom/)
  assert.equal(w.locked, false)
})

test('what started it: each list once, in the order first seen', () => {
  assert.equal(startedBy(['Bugs\ta', 'Bugs\tb']), '2 added to Bugs')
  assert.equal(startedBy(['Queue\ta', 'Bugs\tb', 'Bugs\tc']), '1 added to the Queue, 2 to Bugs')
  assert.equal(startedBy(['tools\ta']), "1 added to the tools' queue")
})

// WORK.md is named only for the Kinds line of its rules, never as a list
const NO_LIST = /WORK\.md(?!'s Rules for building)/

test("the tools' groom: says its own list, and its task names the queue folder and no inbox, never WORK.md", async () => {
  const w = world({ scope: 'tools' })
  await groomOn(w, 'tools', ['A tool.'])
  assert.ok(w.steps.includes("say groom: 1 added to the tools' queue"))
  const task = w.tasks[0]
  assert.match(task, /the item files in \/t\/queue\/tools\//)
  assert.ok(!task.includes('inbox') && !task.includes('work.md'))
  assert.match(task, /run-queue\.sh groom drop tools /)
  assert.doesNotMatch(task, NO_LIST)
  assert.match(task, /\(d\) an item's kind follows the Kinds line in \/r\/WORK\.md's Rules for building/)
})

test("the queues' task names the lists, the decisions, the new titles and the one last line", () => {
  const task = groomPrompt('/t', '/r', 'queues', ['New bug.'])
  assert.match(task, /New: "New bug\."\./)
  assert.match(task, /\(\/t\/queue\/app\/\), the Bugs \(\/t\/queue\/bugs\/\), the Refactor lane \(\/t\/queue\/refactor\/\), the parked ones .* the inbox's pending items \(\/t\/inbox\/\*\.item, /)
  assert.match(task, /against DECISIONS\.md \(git -C \/r show origin\/main:DECISIONS\.md/)
  assert.match(task, /git -C \/r log -5 -p origin\/main -- DECISIONS\.md/)
  assert.match(task, /later\/refactor\//)
  assert.doesNotMatch(task, /ask about one, never drop it|never reorder/)
  assert.match(task, /\/t\/run-queue\.sh groom move <queue\|bugs\|refactor> "<title start>" queued "<why>"/)
  assert.match(task, /Order only with a need, a pin or "Placed: last"/)
  assert.match(task, /proven: \/t\/run-queue\.sh groom drop <queue\|bugs\|refactor> /)
  assert.ok(!task.includes('Once a day'))
  assert.match(task, /End with exactly one last line: READY groom, or FAILED groom · <why>\.$/)
})

test('both scopes carry the fold rules, the pin rule and decide a spec-rewritten item themselves', () => {
  for (const scope of ['queues', 'tools']) {
    const task = groomPrompt('/t', '/r', scope, ['New.'])
    assert.match(task, /\(a\) two or more S · docs items fold into one docs item/)
    assert.match(task, /\(b\) two or more small refactor items \(title starting "Move-out:", S or M\) fold into an open wave of at most 6 parts, or a new wave; L and XL stay alone/)
    assert.match(task, /\(c\) a pin that puts a refactor ahead of an unpinned fix, bug or visible item is moved/)
    assert.match(task, /pin the chain's head right after the last such item \(Pinned: right after "<title>"\)\. /)
    assert.match(task, /code a queued spec's later step rewrites anyway is left as it is/)
    assert.match(task, /linked by Needs stay apart/)
    assert.match(task, /the newer decision wins/)
    assert.match(task, /a Needs loop is broken by the DECISIONS order/)
    assert.match(task, /To fold: /)
    assert.match(task, /every part's facts and every maintainer line/)
    assert.match(task, /never change an item's words, except inside these folds/)
    assert.match(task, /Leave everything else as it is/)
    assert.match(task, /\/t\/run-queue\.sh overlap "<title start>"/)
    assert.match(task, /fold two items only when both change the same code \(the same function, command or screen part\) for the same goal, or ask the same thing/)
    assert.match(task, /A file both only name is no reason to fold: run-queue\.sh, README, DECISIONS, CHANGELOG, or a mod\.rs, lib\.rs or main\.rs list/)
    assert.match(task, /Items linked by Needs stay apart/)
  }
  const q = groomPrompt('/t', '/r', 'queues', ['N.'])
  assert.match(q, /\/t\/queue\/app\//)
  assert.match(q, /\/t\/run-queue\.sh groom drop <queue\|bugs\|refactor> /)
  assert.match(q, /folded into/)
  assert.ok(!q.includes('remove-<name>'))
  assert.doesNotMatch(q, NO_LIST)
  assert.match(q, /\/t\/run-queue\.sh queue-add <name> <file> \[--lane bugs for a Bugs item, --lane refactor for a Refactor item\] --force/)
  const tools = groomPrompt('/t', '/r', 'tools', ['N.'])
  assert.match(tools, /\/t\/run-queue\.sh queue-add <name> <file> --lane tools --force, then for each part still queued \/t\/run-queue\.sh groom drop tools /)
  assert.ok(!tools.includes('remove-<name>'))
})

test('an add the code check finds nothing about: no session, no record afresh, one line saying so, the wants gone', async () => {
  const w = world({ clean: true })
  assert.equal(await groomOn(w, 'Refactor', ['A clean one.', 'Another.']), 0)
  assert.deepEqual(w.asked, ['A clean one.', 'Another.'])
  assert.deepEqual(w.steps, ['say groom: 2 added to the Refactor lane: the code check found nothing, no session'])
  assert.deepEqual(w.wants, [])
  assert.equal(w.locked, false)
})

test('an add the code check does not clear still gets its session', async () => {
  const w = world({ clean: false })
  assert.equal(await groomOn(w, 'Refactor', ['A flagged one.']), 1)
  assert.ok(w.steps.includes('session groom'))
})

test('a sweep: the lock, the task from the Rust command, one session with that task, its record afresh, its summary said', async () => {
  const w = world({ sweep: { kind: 'weekly', count: 54, prompt: 'Sweep these.' } })
  assert.equal(await sweepOn(w), true)
  assert.deepEqual(w.steps, ['sweepTask', 'groomed', 'begin', 'session groom', 'say groom: 1 dropped: Old (tools: shipped in abc1234)'])
  assert.deepEqual(w.tasks, ['Sweep these.'])
  assert.equal(w.locked, false)
})

test('a sweep with nothing due: no session, no record afresh, the lock let go', async () => {
  const w = world({ sweep: null })
  assert.equal(await sweepOn(w), false)
  assert.deepEqual(w.steps, ['sweepTask'])
  assert.equal(w.locked, false)
})

test('a sweep while another groom holds the lock: not asked for, so not marked as begun', async () => {
  const w = world({ locked: true, sweep: { kind: 'daily', count: 1, prompt: 'x' } })
  assert.equal(await sweepOn(w), false)
  assert.deepEqual(w.steps, [])
  assert.equal(w.locked, true)
})

test('a session that moved something tells pr-watch-dev once, in the same words as queue.log', async () => {
  const w = world({ summary: '1 to later: A (tools: x) · 1 to queued: B (tools: y) · 0 deleted' })
  await groomOn(w, 'Bugs', ['A bug.'])
  assert.deepEqual(w.told, ['groom: 1 to later: A (tools: x) · 1 to queued: B (tools: y) · 0 deleted'])
  const s = world({ sweep: { kind: 'refill', count: 3, prompt: 'Refill.' }, summary: '0 to later · 0 deleted · 1 folded: C (refactor: z)' })
  await sweepOn(s)
  assert.equal(s.told.length, 1, 'a sweep that folded did something too')
})

test('a session that did nothing tells nobody, but queue.log has its line', async () => {
  const w = world({ summary: '0 to later · 0 deleted' })
  await groomOn(w, 'Bugs', ['A bug.'])
  assert.deepEqual(w.told, [])
  assert.ok(w.steps.includes('say groom: 0 to later · 0 deleted'))
  const s = world({ sweep: { kind: 'daily', count: 1, prompt: 'x' }, summary: '0 to later · 0 deleted' })
  await sweepOn(s)
  assert.deepEqual(s.told, [])
})

test('a dev chat that is not reached is one queue.log line', async () => {
  const w = world({ told: { status: 'unreached', why: 'no live session named pr-watch-dev' } })
  await groomOn(w, 'Bugs', ['A bug.'])
  assert.equal(w.steps.filter((x) => x.startsWith('say groom: pr-watch-dev not reached')).length, 1)
  assert.ok(w.steps.includes('say groom: pr-watch-dev not reached (no live session named pr-watch-dev)'))
})

test('no groom prompt asks: the maintainer decided the groom never asks (2026-11-08)', () => {
  for (const scope of ['queues', 'tools']) assert.doesNotMatch(groomPrompt('/t', '/r', scope, ['New.']), /groom ask|asks? about|ask the maintainer/i)
})
