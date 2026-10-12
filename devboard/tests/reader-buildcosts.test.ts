// What each build that finished cost on its own: its transcript and its agents' logs, its size and kind from WORK.md
// or work.md as it was built, read once when its answer says READY and kept; parked or gone ones kept as no build;
// one still running read again later; a few new ones a read.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { builds } from '../hooks/reader/buildcosts.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { fakeIo, HOME, STATE, TOOLS } from './world.ts'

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
}

const world = (files: Record<string, string>) => fakeIo({ files, runs: (argv) => {
  if (argv[0] === '/usr/bin/find' && argv.includes('-maxdepth')) return Object.keys(files).find((p) => p.endsWith('/' + argv.at(-1)))
  if (argv[0] === '/usr/bin/find') return Object.keys(files).filter((p) => p.startsWith(argv[1]! + '/')).join('\n')
  if (argv[0] === '/usr/bin/tail') return files[argv[3]!]!.slice(Number(argv[2]!.slice(1)) - 1)
  const shown = argv.join(' ')
  if (shown.endsWith('aaa1111~1:WORK.md')) return '## Queue\n\n1. **An old feature.** *(M · feature)*\n'
  if (shown.endsWith('bbb2222~1:WORK.md')) return '## Bugs\n\n1. **A bug fix** *(S · bug)*\n'
  if (shown === `git -C ${TOOLS} show ccc3333~1:work.md`) return '1. **A tools item.** *(S · feature)*\n'
  return ''
} })

test("each finished build's own cost (its agents' too), size and kind; a parked one is no build; a running one waits", async () => {
  const io = world({ ...FILES })
  const f = filesOf(io)
  expect(await builds(io, f)).toEqual([{ units: 1, size: 'S', kind: 'bug' }, { units: 1.5, size: 'S', kind: 'feature' }])
  expect(await builds(io, f)).toEqual([{ units: 1, size: 'M', kind: 'feature' }, { units: 1, size: 'S', kind: 'bug' },
    { units: 1.5, size: 'S', kind: 'feature' }])                             // two new ones a read: the oldest next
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
