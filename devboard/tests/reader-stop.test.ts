// The reader's Stop: state/STOPPED as runner/ts/stop.ts writes it (how, since when, what it waits for, when it ended),
// its lines for /progress, and the runners' own stops made quiet while it is there. Nothing real is read: made-up files.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { quiet, stop, stopWords } from '../hooks/reader/stop.ts'
import { fakeIo, STATE } from './world.ts'

const STOPPED = STATE + '/STOPPED'
const stopOf = (text?: string) => stop(fakeIo({ files: text === undefined ? {} : { [STOPPED]: text } }), STOPPED)

test('nothing stopped', async () => {
  expect(await stopOf()).toBeNull()
})

test('how, since when, what it waits for, and when it ended', async () => {
  const after = (await stopOf('2026-10-07T18:02:11 after\nwaits: the tests job, on their items\n'))!
  expect(after).toEqual({ how: 'after', since: '18:02', waits: 'the tests job, on their items', ended: '' })
  expect(stopWords(after)).toEqual(['after the current items, pressed at 18:02 · waits for the tests job, on their items'])
  const now = (await stopOf('2026-10-07T18:02:11 now\nwaits: a push or release under way\nended 2026-10-07T18:03:40\n'))!
  expect(now).toEqual({ how: 'now', since: '18:02', waits: '', ended: '18:03' })
  expect(stopWords(now)[0]).toBe('by you at 18:03: nothing runs')
})

test("the runners' own stops are no alarm", () => {
  const why = { item: '', why: 'it ended with no word of its own', said: '', time: '18:03' }
  const d: BoardData = { now: '18:05', runner: { running: false, stopped: { ...why } }, inbox: [],
    watchdog: { running: false, doctors: 0, doctors_max: 3, last: '' },
    bugs: { runner: { running: false, state: 'stopped', stopped: { ...why } } },
    tools: { queue: { next: [], count: 0 }, flight: null, runner: { running: false, state: 'stopped', stopped: { ...why } } } }
  quiet(d)
  expect([d.runner.stopped, d.bugs?.runner.state, d.tools?.runner?.state]).toEqual([null, 'off', 'off'])
})
