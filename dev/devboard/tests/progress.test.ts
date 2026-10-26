// /progress: the board's read said in named sections, one line per thing (specs/progress-format.txt), with no Claude
// turn and no Python; only where the board runs, elsewhere it goes on to whatever else answers /progress.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { RUNNING, STOPPED } from './fixtures.ts'
import { HOME, start, stubs, TOOLS, WS } from './kit.tsx'

const READ = { ...RUNNING, released: [{ tag: 'v1.72.3', time: '00:36', when: '00:36', titles: ['The Review now card test passes every time'] }] }

test('/progress answers in its sections from the same read as the board, no process of its own', async ($, on) => {
  const { calls } = stubs(on, [READ])
  await start($)
  const { text } = await $.command.run({ command: 'progress', args: '' } as never)
  const lines = String(text).split('\n')
  expect(lines.slice(0, 2)).toEqual(['PR Watch dev · 10:41', ''])
  expect(lines[2]).toBe('Released today: 1 (v1.72.3):')
  expect(lines[3]).toBe('  00:36  v1.72.3  The Review now card test passes every time')
  expect(lines).toContain('          52 in its list, 1 more in the inbox')
  expect(lines.slice(-3)).toEqual(['Usage', '  20.0 % of the week · calendar 40.0 % · 20 points to spare',
    '  builds pause past 5 points ahead, no pause from Sun 20:00'])                 // the gate on its own line: too long for one
  expect(calls.reads).toBe(1)
  expect(calls.runs.filter((argv) => argv.some((a) => a.includes('python')))).toEqual([])
})

test('a stopped runner says on what and why', async ($, on) => {
  stubs(on, [STOPPED])
  await start($)
  const { text } = await $.command.run({ command: 'progress', args: '' } as never)
  expect(String(text)).toMatch(/\n  Build   stopped since 00:37: the build session did not finish \(on "The tests never/)
  expect(String(text)).toMatch(/\n          its session's last words: You've hit your weekly limit\n/)
})

test('a runner paused on its own is said under Paused, each with since when', async ($, on) => {
  stubs(on, [{ ...RUNNING, lane_pauses: { bugs: '21:04', tools: '21:05' } }])
  await start($)
  const { text } = await $.command.run({ command: 'progress', args: '' } as never)
  expect(String(text)).toMatch(/\n  Paused  the bug runner by you since 21:04: it goes on at Resume\n {10}the tools runner by you since 21:05: /)
})

test('a read that fails says why in one line', async ($, on) => {
  stubs(on, [RUNNING], { fail: 'gone' })
  await start($)
  const { text } = await $.command.run({ command: 'progress', args: '' } as never)
  expect(text).toBe("Could not read the runners' state: no read in /fixture/read.json")
})

test('outside pr-watch and pr-watch-tools the board does not answer /progress', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  on('command.run', { command: 'progress' }, () => ({ text: 'the skill' }))
  await start($, WS + '/service-orders')
  const { text } = await $.command.run({ command: 'progress', args: '' } as never)
  expect(text).toBe('the skill')
  expect(calls.reads).toBe(0)
})

test('without a read given, the board reads the runners\' files itself, through $.fs and $.process.run', async ($, on) => {
  const log = ['2026-10-07 09:00 start: The next item', '2026-10-07 09:20 stopping: the suite failed twice'].join('\n') + '\n'
  const { calls } = stubs(on, [], { world: { files: { [TOOLS + '/state/queue.log']: log },
    runs: (argv) => (argv[0] === '/bin/ps' ? '  1     0   01:00:00 /sbin/launchd\n' : '') } })
  await start($)
  const { text } = await $.command.run({ command: 'progress', args: '' } as never)
  expect(String(text)).toMatch(/\n  Build   stopped since 09:20: the suite failed twice \(on "The next item"\)\n/)
  expect(calls.runs.some((argv) => argv[0] === '/bin/ps')).toBe(true)
  expect(calls.writes.map(([path]) => path)).toContain(TOOLS + '/state/.progress-seen')   // the time of this look
})

test('/progress --peek leaves the time of the last look as it was', async ($, on) => {
  const { calls } = stubs(on, [], { world: { files: { [TOOLS + '/state/queue.log']: '2026-10-07 09:00 start: The next item\n' } } })
  await start($)
  await $.command.run({ command: 'progress', args: '--peek' } as never)
  expect(calls.writes.map(([path]) => path)).not.toContain(TOOLS + '/state/.progress-seen')
})

test('/progress --all and --since say from when; a --since that is no time reads nothing', async ($, on) => {
  const log = '2026-10-07 09:00   released v1.80.0\n'
  const { calls } = stubs(on, [], { world: { files: { [TOOLS + '/state/queue.log']: log } } })
  await start($)
  const since = await $.command.run({ command: 'progress', args: '--since 2026-10-07T08:00 --peek' } as never)
  expect(String(since.text)).toMatch(/\nReleased since (\w+ )?08:00: 1 \(v1\.80\.0\):\n  09:00  v1\.80\.0\n/)   // its day when not today
  const later = await $.command.run({ command: 'progress', args: '--since 2026-10-07T10:00 --peek' } as never)
  expect(String(later.text)).not.toMatch(/^Released/m)                     // nothing released since: no Released section
  const bad = await $.command.run({ command: 'progress', args: '--since 08:00' } as never)
  expect(bad.text).toBe('Nothing read. Give --since a time like 2026-10-07T08:00.')
  expect(calls.writes.map(([path]) => path)).not.toContain(TOOLS + '/state/.progress-seen')
})
