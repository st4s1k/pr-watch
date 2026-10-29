// What the reader reads with: each command once per read, a file's lines, a log past what one read takes read from
// its end, and the .how files kept between reads.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { DEFAULT } from '../hooks/settings.ts'
import { defaults } from '../hooks/reader/defaultmodel.ts'
import { logLines, memo, replace, splitLines } from '../hooks/reader/io.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

test('a read runs each command once: the same command again gets the first answer', async () => {
  let n = 0
  const io = memo(fakeIo({ runs: () => String(++n) }))
  expect((await io.run(['git', 'tag'])).out).toBe('1')
  expect((await io.run(['git', 'tag'])).out).toBe('1')
  expect((await io.run(['git', 'log'])).out).toBe('2')
  const failing = memo({ ...fakeIo(), run: () => Promise.reject(new Error('no git')) })
  expect(await failing.run(['git', 'tag'])).toEqual({ code: 1, out: '', cut: false })   // a command that cannot start
})

test("a file's lines: no last empty line for a closing newline", () => {
  expect(splitLines('a\nb\n')).toEqual(['a', 'b'])
  expect(splitLines('a\r\nb')).toEqual(['a', 'b'])
  expect(splitLines('')).toEqual([])
})

test('a log past what one read takes is read from its end, its first line cut short left out', async () => {
  const log = STATE + '/queue.log'
  const whole = fakeIo({ files: { [log]: 'one\ntwo\n' } })
  expect(await logLines(whole, log)).toEqual(['one', 'two'])
  const big = fakeIo({ files: { [log]: 'x' }, tooBig: [log], runs: (argv) => (argv[0] === '/usr/bin/tail' ? 'ut short\nthree\nfour\n' : '') })
  expect(await logLines(big, log)).toEqual(['three', 'four'])
  expect(big.ran.at(-1)).toEqual(['/usr/bin/tail', '-c', '4000000', log])
  expect(await logLines(fakeIo(), log)).toEqual([])
})

test('a big log with the same size and time is not read from its end again; a changed one is', async () => {
  const log = STATE + '/kept-queue.log'
  const big = (text: string, mtimeMs: number) => fakeIo({ files: { [log]: text }, mtimes: { [log]: mtimeMs }, tooBig: [log],
    runs: (argv) => (argv[0] === '/usr/bin/tail' ? 'cut\n' + text + '\n' : '') })
  const tails = (io: ReturnType<typeof big>) => io.ran.filter((a) => a[0] === '/usr/bin/tail').length
  const first = big('one', 5)
  expect(await logLines(first, log)).toEqual(['one'])
  const same = big('one', 5)
  expect(await logLines(same, log)).toEqual(['one'])
  const grown = big('one!', 6)
  expect(await logLines(grown, log)).toEqual(['one!'])
  expect([tails(first), tails(same), tails(grown)]).toEqual([1, 0, 1])
})

test('a .how file is read once and kept between reads; one written again under its name is read again', async () => {
  const how = TOOLS + '/sessions/20261007-090000-build.txt.how'
  const files = { [how]: 'default · default · workflows off\nrunner\n', [how.replace('.how', '.model')]: 'claude-opus-5-5\n' }
  const set = { '': DEFAULT, bugs: DEFAULT, testfix: DEFAULT, tools: DEFAULT, rust: DEFAULT }
  const first = fakeIo({ files })
  expect((await defaults(first, TOOLS + '/sessions', set)).model['']).toBe('Opus 5.5')
  expect(first.seen.filter((p) => p === how).length).toBe(1)
  const again = fakeIo({ files })
  await defaults(again, TOOLS + '/sessions', set)
  expect(again.seen).not.toContain(how)
  const rewritten = fakeIo({ files: { ...files, [how]: 'opus · default · workflows off\nrunner\n' } })
  expect((await defaults(rewritten, TOOLS + '/sessions', set)).model['']).toBe('')
  expect(rewritten.seen).toContain(how)
})

test('a file written whole: a temp file moved over it; a move that fails leaves the old file and no temp', async () => {
  const file = STATE + '/.progress-releases.json'
  const io = fakeIo({ files: { [file]: 'old' } })
  await replace(io, file, 'new')
  expect([io.files[file], Object.keys(io.files).filter((p) => p.endsWith('.tmp'))]).toEqual(['new', []])
  const base = fakeIo({ files: { [file]: 'old' } })
  const failing = { ...base, run: async (argv: string[]) => {
    if (argv[0] === '/bin/rm') delete base.files[argv[2]!]
    return { code: argv[0] === '/bin/mv' ? 1 : 0, out: '', cut: false }
  } }
  await replace(failing, file, 'new')
  expect([base.files[file], Object.keys(base.files).filter((p) => p.endsWith('.tmp'))]).toEqual(['old', []])
})
