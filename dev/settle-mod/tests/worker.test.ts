// A worker task through the engine: a peer's message whose first line is `worker: effort=<level>` clears the tab, sets
// the effort and is sent as the fresh chat's first message. Stubs stand for prw-dev (worker take and next, which
// decide), /clear, /effort and the submit; a mock clock moves the 500 ms waits.
import type { On } from 'claude-code'
import { expect, mock, test } from 'claude-code/testing'

const ran = (stdout: string) =>
  ({ value: { exitCode: 0, stdout, stderr: '', isStdoutTruncated: false, isStderrTruncated: false } })
const turn = { answer: '', durationMs: 1, isAborted: false, turnId: 't', reason: 'answer' } as never
const cleared = (id: string) => ({ session_id: id, source: 'clear', session_title: 'pr-watch-dev' }) as never
const peer = (text: string) => ({ origin: { kind: 'peer' }, text }) as never
const task = (effort: string, text: string) => `worker: effort=${effort}\n${text}`

// The mod, interactive. prw-dev as the real one answers: take names a message that starts with the worker line and
// prints nothing for another; next hands a named task over once. `did` is what the tab did, in order.
function world(on: On) {
  const seen = { did: [] as string[], argv: [] as string[][] }
  const kept = new Map<string, string>()
  on('session.start', (_$, e) => ({ cwd: e.cwd }))
  on('turn.complete', () => ({ text: '' }))
  on('classic.SessionStart', () => ({}))
  on('session.receive', (_$, e) => ({ text: e.text }))
  on('session.root', () => ({ value: '/clone' }))
  on('command.register', (_$, e) => ({ value: { command: e.name } }))
  on('process.run', (_$, e) => {
    seen.argv.push([...e.argv])
    if (e.argv[1] !== 'worker') return ran(e.argv[2] === 'resume' && e.argv[5] === 'pr-watch-dev' ? 'resume\n' : '')
    if (e.argv[2] === 'take') {
      const [line = '', ...rest] = String(e.init?.stdin ?? '').split('\n')
      if (!line.startsWith('worker: effort=')) return ran('')
      const name = `task-${kept.size + 1}`
      kept.set(name, JSON.stringify({ effort: line.slice(15), text: rest.join('\n') }))
      return ran(name + '\n')
    }
    const json = kept.get(e.argv[4] ?? '') ?? ''
    kept.delete(e.argv[4] ?? '')
    return ran(json)
  })
  on('command.run', (_$, e) => (seen.did.push(`/${e.command} ${e.args}`.trim()), {}))
  on('prompt.submit', (_$, e) => (seen.did.push(`sent: ${e.text}`), { drop: 'test' }))
  return { seen, clock: mock.clock(on) }
}

test('a worker message clears the tab, sets its effort, then sends the rest', async ($, on) => {
  const { seen, clock } = world(on)
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  expect(await $.session.receive(peer(task('high', 'Build the row.')))).toEqual({ consumed: 'a worker task: the tab clears first' })
  await clock.advance(500)
  expect(seen.did).toEqual(['/clear'])
  await $.classic.SessionStart(cleared('a'))
  await clock.advance(500)
  expect(seen.did).toEqual(['/clear', '/effort high', 'sent: Build the row.'])
  expect(seen.argv).toEqual([
    ['/clone/dev/board-window/target/release/prw-dev', 'worker', 'take', '/clone/dev'],
    ['/clone/dev/board-window/target/release/prw-dev', 'worker', 'next', '/clone/dev', 'task-1'],
  ])
})

test('a message with no worker line is read as before', async ($, on) => {
  const { seen, clock } = world(on)
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  expect(await $.session.receive(peer('Build the row.'))).toEqual({ text: 'Build the row.' })
  await clock.advance(500)
  expect(seen.did).toEqual([])
})

test('a second task waits for the first one\'s turn to end, then gets a clear and an effort of its own', async ($, on) => {
  const { seen, clock } = world(on)
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.session.receive(peer(task('high', 'First.')))
  await $.session.receive(peer(task('medium', 'Second.')))
  await clock.advance(500)
  await $.classic.SessionStart(cleared('a'))
  await clock.advance(500)
  expect(seen.did).toEqual(['/clear', '/effort high', 'sent: First.'])
  await $.turn.complete(turn)
  await clock.advance(500)
  await $.classic.SessionStart(cleared('b'))
  await clock.advance(500)
  expect(seen.did).toEqual(['/clear', '/effort high', 'sent: First.', '/clear', '/effort medium', 'sent: Second.'])
})

test('a turn that ends with no task waiting clears nothing', async ($, on) => {
  const { seen, clock } = world(on)
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.did).toEqual([])
})

test('only a peer\'s message to the main chat is asked about', async ($, on) => {
  const { seen } = world(on)
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  const text = task('high', 'Build the row.')
  expect(await $.session.receive({ origin: { kind: 'bridge' }, text } as never)).toEqual({ text })
  expect(await $.session.receive({ origin: { kind: 'peer' }, text, agentId: 'a' } as never)).toEqual({ text })
  expect(seen.argv).toEqual([])
})

test('not interactive takes no task', async ($, on) => {
  const { seen } = world(on)
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: false })
  const text = task('high', 'Build the row.')
  expect(await $.session.receive(peer(text))).toEqual({ text })
  expect(seen.argv).toEqual([])
})

test('a clear with no task waiting still sends resume', async ($, on) => {
  const { seen, clock } = world(on)
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart(cleared('a'))
  await clock.advance(500)
  expect(seen.did).toEqual(['sent: resume'])
})
