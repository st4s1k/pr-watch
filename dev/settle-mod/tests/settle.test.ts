// The settle mod through the engine: stubs stand for the program that decides (prw-dev settle stop), /clear and the
// submit; a mock clock moves the 500 ms wait. Registered before the first $ call.
import type { On } from 'claude-code'
import { expect, mock, test } from 'claude-code/testing'

// A process.run answer: the result a program gave
const ran = (stdout: string) =>
  ({ value: { exitCode: 0, stdout, stderr: '', isStdoutTruncated: false, isStderrTruncated: false } })
const sub = { agentId: 'a' } as never
const esc = { isAborted: true } as never
const turn = { answer: '', durationMs: 1, isAborted: false, turnId: 't', reason: 'answer' } as never
const started = (source: string, id = 's') => ({ session_id: id, source }) as never

// The mod, interactive, with its engine stubs: what `prw-dev settle stop` prints (in order), the /clear and submit counts.
// `settle resume <tools> <id>` answers as the program does: resume for the first ask of an id, nothing for the next.
function world(on: On, prints: string[]) {
  const seen = { argv: [] as string[][], process: 0, clears: [] as string[], submits: [] as string[] }
  const resumed = new Set<string>()
  on('session.start', (_$, e) => ({ cwd: e.cwd }))
  on('turn.complete', () => ({ text: '' }))
  on('session.root', () => ({ value: '/clone' }))
  on('process.run', (_$, e) => {
    seen.argv.push([...e.argv])
    seen.process++
    if (e.argv[2] !== 'resume') return ran(prints.shift() ?? '')
    const id = e.argv[4] ?? ''
    return ran(resumed.has(id) ? '' : (resumed.add(id), 'resume\n'))
  })
  on('command.run', (_$, e) => (seen.clears.push(e.command), {}))
  on('prompt.submit', (_$, e) => (seen.submits.push(e.text), { drop: 'test' }))
  return { seen, clock: mock.clock(on) }
}

test('a taken flag runs /clear once', async ($, on) => {
  const { seen, clock } = world(on, ['clear\n', ''])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.clears).toEqual(['clear'])
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.clears).toEqual(['clear'])
})

test('no flag runs nothing', async ($, on) => {
  const { seen, clock } = world(on, [''])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.process).toBe(1)
  expect(seen.clears).toEqual([])
})

test('a clear submits resume', async ($, on) => {
  const { seen, clock } = world(on, [])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart(started('startup'))
  await clock.advance(500)
  expect(seen.submits).toEqual([])
  await $.classic.SessionStart(started('clear'))
  await clock.advance(500)
  expect(seen.submits).toEqual(['resume'])
})

test('two starts of one clear submit resume once', async ($, on) => {
  const { seen, clock } = world(on, [])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart(started('clear', 'a'))
  await $.classic.SessionStart(started('clear', 'a'))
  await clock.advance(500)
  expect(seen.submits).toEqual(['resume'])
})

test('a clear typed after a clear has its own resume, and an older start waits for the newest', async ($, on) => {
  const { seen, clock } = world(on, [])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart(started('clear', 'a'))
  await $.classic.SessionStart(started('clear', 'b')) // /clear again before the wait ended: only b's chat is left
  await clock.advance(500)
  expect(seen.submits).toEqual(['resume'])
  await $.classic.SessionStart(started('clear', 'c'))
  await clock.advance(500)
  expect(seen.submits).toEqual(['resume', 'resume'])
})

test('not interactive does nothing', async ($, on) => {
  const { seen, clock } = world(on, ['clear\n'])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: false })
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.process).toBe(0)
  expect(seen.clears).toEqual([])
})

test('it runs the built prw-dev of the clone, and a subagent turn or an Esc runs nothing', async ($, on) => {
  const { seen, clock } = world(on, ['clear\n', 'clear\n', 'clear\n'])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete({ ...(turn as object), ...(sub as object) } as never)
  await $.turn.complete({ ...(turn as object), ...(esc as object) } as never)
  expect(seen.process).toBe(0)
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.argv).toEqual([['/clone/dev/board-window/target/release/prw-dev', 'settle', 'stop', '/clone/dev']])
  expect(seen.clears).toEqual(['clear'])
})
