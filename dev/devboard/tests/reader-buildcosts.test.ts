// What each build that finished cost on its own: its transcript and its agents' logs, its size and kind from its item
// file in dev/queue/<lane>/ (or done/<lane>/), read once when its answer says READY and kept; parked or gone ones kept as no build;
// one still running read again later; a few new ones a read. How long each took: from its answer file's name (when it
// started) to the answer's last write (when it said READY).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { builds } from '../hooks/reader/buildcosts.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { fakeIo, HOME, logRuns, STATE, TOOLS } from './world.ts'

const ANSWERS = TOOLS + '/sessions'
const PROJECTS = HOME + '/.claude/projects/-Users-dev-Workspace-pr-watch-dev'
const KEPT = STATE + '/.build-costs.json'
const reply = (id: string, output: number) =>
  JSON.stringify({ timestamp: '2026-10-07T09:00:00Z', requestId: 'r' + id, message: { id, model: 'claude-opus-5-5', usage: { output_tokens: output } } }) + '\n'

// A build's answer file, its session id and its lane; its transcript with replies of <outputs> tokens
function build(name: string, said: string, lane: string, sid: string, outputs: number[] = []) {
  return { [ANSWERS + '/' + name]: said, [ANSWERS + '/' + name + '.sid']: sid + '\n',
    [ANSWERS + '/' + name + '.how']: 'opus · xhigh · workflows off\n' + lane + '\n\n',
    ...(outputs.length ? { [PROJECTS + '/' + sid + '.jsonl']: outputs.map((o, k) => reply(sid + k, o)).join('') } : {}) }
}

const FILES = {
  ...build('20261007-0800-build.txt', 'Built it.\nREADY aaa1111 An old feature.', 'runner', 's1', [200000]),
  ...build('20261007-0900-build.txt', 'PARKED the look is not settled', 'runner', 's2', [100000]),
  ...build('20261007-1000-build.txt', 'READY bbb2222 A bug fix.\nThe review is done.', 'bugs', 's3', [100000]),   // its result not last
  ...build('20261007-1100-build.txt', 'READY ccc3333 A tools item.', 'tools', 's4', [300000]),
  ...build('20261007-1130-build.txt', '', 'runner', 's5', [100000]),            // still running
  [PROJECTS + '/s3/subagents/agent-1.jsonl']: reply('x', 100000),               // the bug build's agent
  [TOOLS + '/queue/done/app/an-old-feature.item']: '**An old feature.** *(M · feature)*\n',   // the item files: size and kind
  [TOOLS + '/queue/done/bugs/a-bug-fix.item']: '**A bug fix** *(S · bug)*\n',
  [TOOLS + '/queue/done/tools/a-tools-item.item']: '**A tools item.** *(S · feature)*\n',
}

const world = (files: Record<string, string>, mtimes: Record<string, number> = {}) => fakeIo({ files, mtimes, runs: logRuns(files) })

test("each finished build's own cost (its agents' too), size and kind; a parked one is no build; a running one waits", async () => {
  const io = world({ ...FILES })
  const f = filesOf(io)
  expect(await builds(io, f)).toEqual([{ units: 1, size: 'S', kind: 'bug', minutes: 120 },   // the world's now is 12:00
    { units: 1.5, size: 'S', kind: 'feature', minutes: 60 }])
  expect(await builds(io, f)).toEqual([{ units: 1, size: 'M', kind: 'feature', minutes: 240 },
    { units: 1, size: 'S', kind: 'bug', minutes: 120 }, { units: 1.5, size: 'S', kind: 'feature', minutes: 60 }])   // two new ones a read: the oldest next
  expect(Object.entries(JSON.parse(io.files[KEPT]!)).map(([n, k]) => [n.slice(9, 13), (k as { units: unknown }).units]))
    .toEqual([['0800', 1], ['0900', null], ['1000', 1], ['1100', 1.5]])     // the running one not kept
  io.files[ANSWERS + '/20261007-1130-build.txt'] = 'READY ddd4444 Done now.'
  const again = world(io.files)
  expect((await builds(again, filesOf(again))).length).toBe(4)
  expect(again.ran.filter((a) => a[0] === '/usr/bin/tail').map((a) => a[3])).toEqual([PROJECTS + '/s5.jsonl'])   // the kept ones not read again
})

test('a session with no answer 12 h on is kept as no build; kept builds past the newest 60 are dropped', async () => {
  const old = '20261006-2300-build.txt'
  const io = fakeIo({ files: { ...build(old, '', 'runner', 's9'), [KEPT]: JSON.stringify({ '20260901-0000-build.txt': { units: 5 } }) },
    mtimes: { [ANSWERS + '/' + old]: new Date(2026, 9, 6, 23, 0).getTime() } })
  expect(await builds(io, filesOf(io))).toEqual([])
  expect(JSON.parse(io.files[KEPT]!)).toEqual({ [old]: { units: null } })
})

test('a READY build whose logs are not found, or not read whole, is no build to go by: never a cost of 0', async () => {
  const files = { ...build('20261007-1000-build.txt', 'READY aaa1111 Found nowhere.', 'runner', 's7'),
    ...build('20261007-1100-build.txt', 'READY bbb2222 Read short.', 'runner', 's8', [100000]) }
  const io = fakeIo({ files, runs: (argv) => (argv[0] === '/usr/bin/find' && argv.at(-1) === 's8.jsonl' ? PROJECTS + '/s8.jsonl' : '') })
  expect(await builds(io, filesOf(io))).toEqual([])                         // the tail of s8 gave nothing
  expect(JSON.parse(io.files[KEPT]!)).toEqual({ '20261007-1000-build.txt': { units: null }, '20261007-1100-build.txt': { units: null } })
})

test('an Antigravity build (a conversation id, its tokens, no Claude log) is no build to go by: it spent none of the Claude week', async () => {
  const files = { ...build('20261030-2000-build.txt', 'READY ddd4444 Built on Antigravity.', 'tools', 'conv-1'),
    [ANSWERS + '/20261030-2000-build.txt.tokens']: '28638\n' }
  const io = fakeIo({ files, runs: () => '' })
  expect(await builds(io, filesOf(io))).toEqual([])
})

test('how long a build took: its name to its READY, to the second; one kept before minutes were gets them once', async () => {
  const io = world({ ...build('20261007-091530-build.txt', 'READY aaa1111 Timed.', 'runner', 's1', [100000]),
    ...build('20261007-0800-build.txt', 'READY bbb2222 Kept.', 'bugs', 's2'), ...build('20261007-0700-build.txt', '', 'bugs', 's3'),
    [KEPT]: JSON.stringify({ '20261007-0800-build.txt': { units: 2, size: 'S', kind: 'bug' },
      '20261007-0700-build.txt': { units: 3, size: 'S', kind: 'bug' } }) },
  { [ANSWERS + '/20261007-091530-build.txt']: new Date(2026, 9, 7, 9, 45, 0).getTime(),
    [ANSWERS + '/20261007-0800-build.txt']: new Date(2026, 9, 7, 8, 9, 0).getTime() })
  delete io.files[ANSWERS + '/20261007-0700-build.txt']                    // its answer gone
  expect((await builds(io, filesOf(io))).map((b) => b.minutes)).toEqual([null, 9, 29.5])
  expect(JSON.parse(io.files[KEPT]!)['20261007-0800-build.txt']).toEqual({ units: 2, size: 'S', kind: 'bug', minutes: 9 })
})

test("a build that follows a plan session, or took over from a failed build, costs them too: its .how names them", async () => {
  const how = 'retry · opus · high · workflows off\nrunner\nqueue\n20261007-0800-plan.txt 20261007-0805-plan.txt\n20261007-0810-build.txt\n'
  const files = {
    ...build('20261007-0800-plan.txt', 'READY /plans/x.md', 'runner', 'p1', [100000]),
    ...build('20261007-0805-plan.txt', 'READY /plans/x.md', 'runner', 'p2', [100000]),
    ...build('20261007-0810-build.txt', 'FAILED x · plan wrong: no file', 'runner', 'f1', [100000]),
    ...build('20261007-0820-build.txt', 'READY bbb2222 A bug fix.', 'runner', 'b1', [100000]),
  }
  files[ANSWERS + '/20261007-0820-build.txt.how'] = how
  const io = world(files)
  const got = await builds(io, filesOf(io))
  expect(got.at(-1)).toMatchObject({ units: 2 })                                       // its own, two plans, the failed build: 0.5 M each
  io.files[ANSWERS + '/20261007-0820-build.txt.how'] = 'build · opus · high · workflows off\nrunner\nqueue\n'
  delete io.files[KEPT]
  expect((await builds(io, filesOf(io))).at(-1)).toMatchObject({ units: 0.5 })         // nothing named: its own alone
})
