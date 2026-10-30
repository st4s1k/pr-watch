// The board's read of the runners' session settings and what a running session runs on (the runner's part:
// runner/ts/tests/settings.test.mjs): state/sessions.json each part checked, the defaults otherwise; a runner session found by its pid
// with its .how and its last steps. Made-up files and processes only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { sessions } from '../hooks/reader/sessions.ts'
import { readSettings } from '../hooks/reader/sessionsettings.ts'
import { DEFAULT } from '../hooks/settings.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const FILE = STATE + '/sessions.json'
const ANSWER = TOOLS + '/sessions/20261007-0100-build.txt'

test('what the board wrote, each part checked, the defaults otherwise', async () => {
  expect(await readSettings(fakeIo(), FILE)).toEqual({ '': DEFAULT, bugs: DEFAULT, testfix: DEFAULT, tools: DEFAULT, rust: DEFAULT })
  const written = JSON.stringify({ '': { plan: { model: 'opus[1m]', effort: 'max' }, build: { model: 'haiku', effort: 'low' }, workflows: true },
    bugs: { plan: { model: 'x; rm -rf /', effort: 'huge' }, build: { model: 5, effort: ['high'] }, workflows: 'yes' },
    tools: { build: { model: 'sonnet', effort: 'high' } } })
  expect(await readSettings(fakeIo({ files: { [FILE]: written } }), FILE)).toEqual({
    '': { plan: { model: 'opus[1m]', effort: 'max' }, build: { model: 'haiku', effort: 'low' }, workflows: true, source: 'api' }, bugs: DEFAULT,
    testfix: DEFAULT, tools: { plan: DEFAULT.plan, build: { model: 'sonnet', effort: 'high' }, workflows: false, source: 'api' }, rust: DEFAULT })
  const sources = JSON.stringify({ '': { source: 'subscription' }, bugs: { source: 'x; rm -rf /' }, tools: { source: 'antigravity' } })   // one of the three
  const got = await readSettings(fakeIo({ files: { [FILE]: sources } }), FILE)
  expect([got[''].source, got.bugs.source, got.testfix.source, got.tools.source]).toEqual(['subscription', 'api', 'api', 'antigravity'])
  const before = JSON.stringify({ tools: { cloud: true }, bugs: { cloud: 'yes' }, testfix: { model: 'opus', cloud: true } })   // from before the sources: a cloud read as the subscription, else the API credit
  const old = await readSettings(fakeIo({ files: { [FILE]: before } }), FILE)
  expect([old[''].source, old.bugs.source, old.testfix.source, old.tools.source]).toEqual(['api', 'api', 'subscription', 'subscription'])
  const stored = JSON.stringify({ tools: { source: 'cloud' } })   // the cloud left the sources (2026-10-30)
  expect((await readSettings(fakeIo({ files: { [FILE]: stored } }), FILE)).tools.source).toBe('subscription')
  expect((await readSettings(fakeIo({ files: { [FILE]: 'not json' } }), FILE)).bugs).toEqual(DEFAULT)
})

test('a lane from before the split (one model, one effort) reads as a plan on Opus and a build on its model, both by size', async () => {
  const written = JSON.stringify({ '': { model: 'opus', effort: 'max', workflows: true }, bugs: { model: 'default', effort: 'low' },
    tools: { effort: 'high' } })
  const got = await readSettings(fakeIo({ files: { [FILE]: written } }), FILE)
  expect(got['']).toEqual({ plan: { model: 'opus', effort: 'by-size' }, build: { model: 'opus', effort: 'by-size' }, workflows: true,
    source: 'api' })
  expect(got.bugs.build).toEqual({ model: 'sonnet', effort: 'by-size' })               // "default" there: Sonnet
  expect(got.tools.build).toEqual({ model: 'sonnet', effort: 'by-size' })
  const bad = JSON.stringify({ '': { model: 'x; rm -rf /', effort: 'huge', workflows: true } })    // as the runner reads it
  expect((await readSettings(fakeIo({ files: { [FILE]: bad } }), FILE))['']).toEqual({ ...DEFAULT, workflows: true })
})

test('a running session is found by its pid and says what it runs on', async () => {
  const io = fakeIo({ files: { [ANSWER + '.pid']: '4242\n', [ANSWER + '.how']: 'opus · max · workflows on\n',
    [ANSWER + '.live']: '01:00 run    x\n01:01 edit   y\n' } })
  const live = (ppid: string) => ({ pid: ppid + '1', ppid, secs: 60, command: `/opt/homebrew/bin/node --no-warnings ${TOOLS}/runner/ts/cli.mjs live ${ANSWER} build` })
  const table = [live('100'), { pid: '4242', ppid: '100', secs: 60, command: 'claude -p Do the task.' },
    live('200'), { pid: '1', ppid: '200', secs: 60, command: 'claude -p Another task.' }]           // no answer has its pid
  const { own } = await sessions(io, filesOf(io), table, { bugs: new Set(), testfix: new Set(), tools: new Set(), rust: new Set() }, { store: {}, read: new Set() }, false)
  expect(own.map((s) => [s.pid, s.how, s.steps])).toEqual([['4242', 'opus · max · workflows on', ['01:00 run    x', '01:01 edit   y']],
    ['1', '', []]])
})
