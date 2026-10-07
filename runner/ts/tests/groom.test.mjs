// The daily groom session (runner/ts/groom.ts) on a made-up world: the feature runner only, once a day, marked as
// begun before its session, its record afresh, its two queue.log lines, the tools' work.md committed after it, even
// when the session did not finish; its task names the runner's folders. The bash side:
// devboard/tests/test_groomday.py. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { DAY, groomDay, groomPrompt } from '../groom.ts'

// A made-up world: the lane, the seconds since the last groom (null: never), the session's result; each step it took,
// in order
function world({ lane = '', ago = null, result = 'READY groom' } = {}) {
  const w = {
    t: '/t', repo: '/r', lane, steps: [],
    groomedAgo: () => ago,
    groomed: () => w.steps.push('groomed'),
    begin: () => w.steps.push('begin'),
    summary: () => '1 dropped: Old (tools: shipped in abc1234) · 0 asked',
    session: async (task, label) => {
      w.steps.push(`session ${label}`)
      w.task = task
      return { result, answer: '/t/sessions/x-groom.txt', limited: false, offline: false }
    },
    commitWork: () => w.steps.push('commit'),
    say: (line) => w.steps.push(`say ${line}`),
  }
  return w
}

test('never groomed: marked first, its record afresh, one groom session, what it did said, work.md committed', async () => {
  const w = world()
  assert.equal(await groomDay(w), true)
  assert.deepEqual(w.steps, ['groomed', 'begin', 'say groom: the daily look for what shipped or is there twice',
    'session groom', 'say groom: 1 dropped: Old (tools: shipped in abc1234) · 0 asked', 'commit'])
  assert.equal(w.task, groomPrompt('/t', '/r'))
})

test('a groom session that did not finish: what it did is still said, and what it dropped committed', async () => {
  const w = world({ result: 'FAILED groom · no network' })
  await groomDay(w)
  assert.deepEqual(w.steps.slice(-2), ['say groom: 1 dropped: Old (tools: shipped in abc1234) · 0 asked', 'commit'])
})

test('once a day: a groom 23 h ago does not run again, one 25 h ago does, and one a day ago does', async () => {
  const hours = 3600
  const within = world({ ago: 23 * hours })
  assert.equal(await groomDay(within), false)
  assert.deepEqual(within.steps, [])
  assert.equal(await groomDay(world({ ago: 25 * hours })), true)
  assert.equal(await groomDay(world({ ago: DAY })), true)
  assert.equal(DAY, 24 * hours)
})

test('the bug runner and the tools runner never groom', async () => {
  for (const lane of ['bugs', 'tools']) {
    const w = world({ lane })
    assert.equal(await groomDay(w), false)
    assert.deepEqual(w.steps, [])
  }
})

test("the groom's task names the lists, the runner's folders and the one last line", () => {
  const task = groomPrompt('/t', '/r')
  assert.match(task, /git -C \/r show origin\/main:WORK\.md\), the inbox's pending items \(\/t\/inbox\/\*\.item, /)
  assert.match(task, /the dev tools' own queue \(\/t\/work\.md, its "## Queue \(in order\)"\)/)
  assert.match(task, /Drop only what you prove: \/t\/runner\/groom\.py drop <queue\|bugs\|waiting\|tools> /)
  assert.match(task, /End with exactly one last line: READY groom, or FAILED groom · <why>\.$/)
})
