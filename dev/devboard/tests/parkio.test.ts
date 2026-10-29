// Park on a Queue row (the maintainer, 2026-10-25): a row that is still a file in an inbox is parked by queuedir (its
// file to Parked, no runner needed), the runner's own park only when it is not in an inbox; a failure's toast is one
// line of the failure's own words, cut on a character (never in half).
import { expect } from 'claude-code/testing'
import type { EngineInterface } from 'claude-code'
import { test } from './test.ts'
import { afterPark, failureLine, parkHere } from '../hooks/parkio.ts'
import { afterVip } from '../hooks/vipio.ts'
import { RUNNING, RUST_QUEUED } from './fixtures.ts'
import { board } from '../hooks/state.ts'

function engine(exits: number[], stderr = '') {
  const calls: string[][] = []
  const toasts: string[] = []
  const $ = {
    clock: { now: async () => Date.now() },
    ui: { invalidate: () => {}, toast: (t: string) => { toasts.push(t) } },
    process: { run: async (argv: string[]) => { calls.push(argv.slice(2)); return { exitCode: exits.shift() ?? 0, stdout: '', stderr } } },
  } as unknown as EngineInterface
  return { $, calls, toasts }
}

test('Park on a row still in an inbox goes through queuedir parkinbox and stops there', async () => {
  board.tools = '/t'
  const e = engine([0])
  await parkHere(e.$, 'queue', 'Some item.')
  expect(e.calls).toEqual([['queuedir', 'parkinbox', 'Some item.', 'parked by you']])
  expect(e.toasts).toEqual([])
})

test('Park on a row that is no inbox file falls through to the runner park', async () => {
  board.tools = '/t'
  const e = engine([1, 0])
  await parkHere(e.$, 'bugs', 'Some bug.')
  expect(e.calls.map((c) => c[0] + ' ' + c[1])).toEqual(['queuedir parkinbox', 'park -'])
})

test("the runner park is told the row's queue folder", async () => {
  board.tools = '/t'
  for (const [list, lane] of [['queue', 'app'], ['bugs', 'bugs'], ['testfix', 'tests'], ['rust', 'rust']] as const) {
    const e = engine([1, 0])
    await parkHere(e.$, list, 'Some item.')
    expect(e.calls[1]).toEqual(['park', '-', 'parked by you', 'Some item.', lane])
  }
})

test("a failure's toast is one line, whole characters", async () => {
  board.tools = '/t'
  const log = '2026-10-25 20:18 waits for the runner\'s park of -, then pushes the park of -\n2026-10-25 20:19 park: no queue item matches "' + 'é'.repeat(300)
  const e = engine([1, 1], log)
  await parkHere(e.$, 'queue', 'x')
  expect(e.toasts).toHaveLength(1)
  expect(e.toasts[0]).not.toContain('\n')
  expect(e.toasts[0]).not.toContain('�')
  expect(failureLine('a\nb')).toBe('b')
  expect(Array.from(failureLine('😀'.repeat(300))).every((c) => c === '😀' || c === '…')).toBe(true)
})

test('the row leaves its own lane at once and the other lanes stay: Park and VIP, the Rust queue too', () => {
  const d = { ...RUNNING, rust: RUST_QUEUED }
  const parked = afterPark(d, 'rust', 'Rust piece 2', new Date(2026, 9, 29, 10, 0))
  expect(parked.rust!.queue!.next.map((i) => i.title)).toEqual(['Rust piece 1', 'Rust piece 3'])
  expect(parked.parked!.rust![0]!.title).toBe('Rust piece 2')
  expect(parked.queue).toEqual(d.queue)
  const vip = afterVip(d, 'rust', 'Rust piece 3', true)
  expect(vip.rust!.queue!.next.map((i) => [i.title, !!i.vip])).toEqual([['Rust piece 3', true], ['Rust piece 1', false], ['Rust piece 2', false]])   // a VIP builds first
  expect(afterVip(vip, 'rust', 'Rust piece 3', false).rust!.queue!.next.some((i) => i.vip)).toBe(false)
  expect(vip.queue).toEqual(d.queue)
})
