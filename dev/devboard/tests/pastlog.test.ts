// A log's past days (reader/io.ts pastLogLines): the gzipped days in state/archive/ then today's file, so "shipped this
// week" still counts a ship from 3 days ago after the daily move (board-window/src/control/logs.rs). A made-up world: gzip -dc is
// answered by `runs`.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { pastLogLines } from '../hooks/reader/io.ts'
import { fakeIo, STATE } from './world.ts'

const ARCHIVE = STATE + '/archive'
const OLD = ARCHIVE + '/queue-2026-10-04.log.gz'

test('shipped 3 days ago still counts: its .gz line comes before today\'s', async () => {
  const io = fakeIo({
    files: { [OLD]: 'gzip', [STATE + '/queue.log']: '2026-10-07 09:00 [tools]   today\n',
      [ARCHIVE + '/live-2026-10-04.log.gz']: 'gzip', [ARCHIVE + '/queue-2026-10-06.log']: '2026-10-06 10:00 yesterday\n' },
    runs: (argv) => (argv[0] === '/usr/bin/gzip' && argv.at(-1) === OLD ? '2026-10-04 10:00 [bugs]   released v1.2.3\n' : undefined),
  })
  const lines = await pastLogLines(io, STATE + '/queue.log')
  expect(lines).toEqual(['2026-10-04 10:00 [bugs]   released v1.2.3', '2026-10-06 10:00 yesterday', '2026-10-07 09:00 [tools]   today'])
  expect(lines.some((l) => l.includes(' released v'))).toBe(true)
})

test('an archive day is unzipped once while it stays as it is', async () => {
  const file = ARCHIVE + '/queue-2026-10-05.log.gz'       // its own path: the kept days live as long as the board does
  const io = fakeIo({ files: { [file]: 'gzip' }, runs: () => '2026-10-05 10:00 a line\n' })
  await pastLogLines(io, STATE + '/queue.log')
  await pastLogLines(io, STATE + '/queue.log')
  expect(io.ran.filter((argv) => argv[0] === '/usr/bin/gzip').length).toBe(1)
})

test('no archive folder: today\'s file only', async () => {
  const io = fakeIo({ files: { [STATE + '/queue.log']: 'one\ntwo\n' } })
  expect(await pastLogLines(io, STATE + '/queue.log')).toEqual(['one', 'two'])
})

test('a day past what one command prints: its last 4 MB, the first line cut short', async () => {
  const file = ARCHIVE + '/queue-2026-10-06.log.gz'
  const io = fakeIo({ files: { [file]: 'gzip' }, runs: (argv) => (argv[0] === '/usr/bin/gzip' ? 'first\n' : 'cut sh\nlast line\n') })
  const cut = io.run
  io.run = async (argv, ms) => (argv[0] === '/usr/bin/gzip' ? { ...(await cut(argv, ms)), cut: true } : cut(argv, ms))
  expect(await pastLogLines(io, STATE + '/queue.log')).toEqual(['last line'])
})
