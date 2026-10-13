// The board's read of the runners' session settings and what a running session runs on (the board's part of
// test_settings.py): state/sessions.json each part checked, the defaults otherwise; a runner session found by its pid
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
  expect(await readSettings(fakeIo(), FILE)).toEqual({ '': DEFAULT, bugs: DEFAULT, tools: DEFAULT })
  const written = JSON.stringify({ '': { model: 'opus[1m]', effort: 'max', workflows: true },
    bugs: { model: 'x; rm -rf /', effort: 'huge', workflows: 'yes' }, tools: { model: 'sonnet', effort: 'high' } })
  expect(await readSettings(fakeIo({ files: { [FILE]: written } }), FILE)).toEqual({
    '': { model: 'opus[1m]', effort: 'max', workflows: true }, bugs: DEFAULT, tools: { model: 'sonnet', effort: 'high', workflows: false } })
  expect((await readSettings(fakeIo({ files: { [FILE]: 'not json' } }), FILE)).bugs).toEqual(DEFAULT)
})

test('a running session is found by its pid and says what it runs on', async () => {
  const io = fakeIo({ files: { [ANSWER + '.pid']: '4242\n', [ANSWER + '.how']: 'opus · max · workflows on\n',
    [ANSWER + '.live']: '01:00 run    x\n01:01 edit   y\n' } })
  const live = (ppid: string) => ({ pid: ppid + '1', ppid, secs: 60, command: `/usr/bin/python3 ${TOOLS}/runner/live.py ${ANSWER} build` })
  const table = [live('100'), { pid: '4242', ppid: '100', secs: 60, command: 'claude -p Do the task.' },
    live('200'), { pid: '1', ppid: '200', secs: 60, command: 'claude -p Another task.' }]           // no answer has its pid
  const { own } = await sessions(io, filesOf(io), table, { bugs: new Set(), tools: new Set() }, { store: {}, read: new Set() }, false)
  expect(own.map((s) => [s.pid, s.how, s.steps])).toEqual([['4242', 'opus · max · workflows on', ['01:00 run    x', '01:01 edit   y']],
    ['1', '', []]])
})
