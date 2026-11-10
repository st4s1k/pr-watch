// What a runner session cost: each reply's tokens weighed as usage.py weighs them, each reply once, a log read on from
// where the last read stopped (it grows while its session runs), a log written anew read from its start.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { cost, costsOf, units, unitsOf, type Costs } from '../hooks/reader/cost.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { fakeIo, HOME, STATE } from './world.ts'

const CWD = HOME + '/Workspace/pr-watch-dev'
const LOG = HOME + '/.claude/projects/-Users-dev-Workspace-pr-watch-dev/s1.jsonl'
const RECORD = { [HOME + '/.claude/sessions/4242.json']: JSON.stringify({ sessionId: 's1', cwd: CWD }) }
const reply = (id: string, output: number, model = 'claude-opus-5-5') =>
  JSON.stringify({ timestamp: '2026-10-07T09:00:00Z', requestId: 'r' + id, message: { id, model, usage: { output_tokens: output } } }) + '\n'

// A world whose tail -c +N gives the file from its Nth byte (ASCII here: a byte is a character)
const world = (text: string) => fakeIo({ files: { ...RECORD, [LOG]: text }, runs: (argv) => {
  if (argv[0] !== '/usr/bin/tail') return ''
  return text.slice(Number(argv[2]!.slice(1)) - 1)
} })

test("a reply's units: output 5, input 1, cache writes 1.25 or 2, cache reads 0.1; Fable 2.0, Sonnet 0.6 of Opus, Haiku 0.2", () => {
  const usage = { input_tokens: 10, output_tokens: 2, cache_read_input_tokens: 100, cache_creation_input_tokens: 30,
    cache_creation: { ephemeral_1h_input_tokens: 10 } }
  expect(units(usage, 'claude-opus-5-5')).toBe(10 + 10 + 25 + 20 + 10)
  expect(units({ output_tokens: 10 }, 'claude-fable-5-2')).toBe(100)
  expect(units({ output_tokens: 10 }, 'claude-opus-5-5')).toBe(50)
  expect(units({ output_tokens: 10 }, 'claude-sonnet-5-5')).toBe(30)
  expect(units({ output_tokens: 10 }, 'claude-haiku-4-5')).toBe(10)
})

test('a log is read on from where the last read stopped, each reply once, a log written anew from its start', async () => {
  const costs: Costs = { store: {}, read: new Set() }
  const first = reply('a', 100000) + reply('a', 100000)                 // one reply's two lines: counted once
  expect(await cost(world(first), '4242', costs)).toBe(0.5)
  expect(costs.store[LOG]!.at).toBe(first.length)
  const grown = first + reply('b', 200000) + '{"half a line'
  const io = world(grown)
  expect(await cost(io, '4242', costs)).toBe(1.5)                       // the half line waits for the next read
  expect(io.ran.find((a) => a[0] === '/usr/bin/tail')).toEqual(['/usr/bin/tail', '-c', '+' + (first.length + 1), LOG])
  expect(await cost(world(reply('c', 20000)), '4242', costs)).toBe(0.1)  // smaller than where it stopped: a new log
  expect(costs.read.has(LOG)).toBe(true)
  expect(await cost(fakeIo(), '4242', costs)).toBeNull()                // no record of the session
})

test('one line past what one read takes (4 MiB) is gone past, not read again at every read', async () => {
  const costs: Costs = { store: {}, read: new Set() }
  const base = world('x'.repeat(50) + '\n' + reply('a', 100000))
  const io = { ...base, run: async (argv: string[]) => (argv[0] === '/usr/bin/tail' && argv[2] === '+1'
    ? { code: 0, out: 'x'.repeat(40), cut: true } : base.run(argv)) }   // its first 40 bytes, cut: no newline in them
  expect(await cost(io, '4242', costs)).toBe(0)
  expect(costs.store[LOG]!.at).toBe(40)
  expect(await cost(io, '4242', costs)).toBe(0.5)                          // the rest of that line, then the reply
})

test("a whole log's units, read a part at a time; a read that stops short gives none", async () => {
  const text = reply('a', 100000) + reply('b', 100000) + reply('c', 200000)
  const part = reply('a', 1).length + 10                                    // a part holds one line and a piece of the next
  const io = fakeIo({ files: { [LOG]: text }, runs: (argv) => (argv[0] === '/usr/bin/tail' ? text.slice(Number(argv[2]!.slice(1)) - 1) : '') })
  const parts = { ...io, run: async (argv: string[]) => {
    const all = await io.run(argv)
    return all.out.length > part ? { ...all, out: all.out.slice(0, part), cut: true } : all
  } }
  expect(await unitsOf(parts, LOG)).toBe(2000000)
  expect(io.ran.filter((a) => a[0] === '/usr/bin/tail').length).toBe(3)
  expect(await unitsOf(fakeIo({ files: { [LOG]: text } }), LOG)).toBeNull()   // the tail gave nothing
})

test('the places are written whole when they changed: a temp file moved over the old one', async () => {
  const io = world(reply('a', 100000))
  const { costs, save } = await costsOf(io, filesOf(io))
  await cost(io, '4242', costs)
  await save()
  const file = STATE + '/.progress-cost-places.json'
  expect(Object.keys(JSON.parse(io.files[file]!))).toEqual([LOG])
  expect(Object.keys(io.files).filter((p) => p.endsWith('.tmp'))).toEqual([])
  expect(io.ran.find((a) => a[0] === '/bin/mv')?.[3]).toBe(file)
  const again = world(reply('a', 100000))
  again.files[file] = io.files[file]!
  const second = await costsOf(again, filesOf(again))
  await cost(again, '4242', second.costs)
  await second.save()
  expect(again.ran.some((a) => a[0] === '/bin/mv')).toBe(false)           // nothing new: nothing written
})
