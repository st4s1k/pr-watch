// /progress: the board's read said in a few plain lines, with no Claude turn and no Python; only where the board runs,
// elsewhere it goes on to whatever else answers /progress.
import { expect, test } from 'claude-code/testing'
import { RUNNING, STOPPED } from './fixtures.ts'
import { HOME, start, stubs, TOOLS } from './kit.tsx'

const READ = { ...RUNNING, released: [{ tag: 'v1.72.3', time: '00:36', when: '00:36', titles: ['The Review now card test passes every time'] }] }

test('/progress answers in plain lines from the same read as the board, no process of its own', async ($, on) => {
  const { calls } = stubs(on, [READ])
  await start($)
  const { text } = await $.command.run({ command: 'progress', args: '' } as never)
  const lines = String(text).split('\n')
  expect(lines[0]).toBe('Released v1.72.3 (00:36): The Review now card test passes every time')
  expect(lines).toContain('Inbox (joins the queue at the next build): An update says the app restarts')
  expect(lines.at(-1)).toBe('Usage: 20% of the week, 20 % behind of the calendar (40%; builds pause at 5 % ahead, off from 95 % of the week).')
  expect(calls.reads).toBe(1)
  expect(calls.runs.filter((argv) => argv.some((a) => a.includes('python')))).toEqual([])
})

test('a stopped runner says on what and why', async ($, on) => {
  stubs(on, [STOPPED])
  await start($)
  const { text } = await $.command.run({ command: 'progress', args: '' } as never)
  expect(String(text)).toMatch(/The runner is NOT running\. Last line: /)
  expect(String(text)).toMatch(/Stopped on: /)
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
  await start($, HOME + '/Workspace/acme-orders')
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
  expect(String(text)).toMatch(/The runner is NOT running\. Last line: 09:20 stopping: the suite failed twice/)
  expect(String(text)).toMatch(/Stopped on: The next item \(09:20\): the suite failed twice/)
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
  expect(String(since.text).split('\n')[0]).toMatch(/^Released v1\.80\.0 \(09:00\)/)
  const later = await $.command.run({ command: 'progress', args: '--since 2026-10-07T10:00 --peek' } as never)
  expect(String(later.text).split('\n')[0]).toBe('Nothing released since 10:00.')
  const bad = await $.command.run({ command: 'progress', args: '--since 08:00' } as never)
  expect(bad.text).toBe('/progress --since takes a time as 2026-10-07T08:00; nothing read.')
  expect(calls.writes.map(([path]) => path)).not.toContain(TOOLS + '/state/.progress-seen')
})
