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
// `settle resume <tools> <id>` answers as the program does: resume for the first ask of an id with a grant, else nothing.
// `granted`: the ids whose clear was the dev chat's, as the start hook leaves them (none named: every id).
function world(on: On, prints: string[], granted?: string[]) {
  const seen = {
    argv: [] as string[][], process: 0, clears: [] as string[], submits: [] as string[],
    logs: [] as string[], stdin: [] as unknown[], registered: [] as string[], refuse: false, noProgram: false, refuseClear: false, during: undefined as (() => unknown) | undefined,
  }
  const resumed = new Set<string>()
  on('session.start', (_$, e) => ({ cwd: e.cwd }))
  on('turn.complete', () => ({ text: '' }))
  on('turn.start', (_$, e) => ({ turnId: e.turnId }))
  on('session.root', () => ({ value: '/clone' }))
  on('process.run', async (_$, e) => {
    seen.argv.push([...e.argv])
    seen.process++
    if (e.argv[2] === 'stop') seen.stdin.push(e.init?.stdin)
    if (seen.noProgram) throw new Error('spawn failed')
    if (e.argv[2] !== 'resume') return ran(prints.shift() ?? '')
    const id = e.argv[4] ?? ''
    await seen.during?.()
    return ran((granted && !granted.includes(id)) || resumed.has(id) ? '' : (resumed.add(id), 'resume\n'))
  })
  on('command.run', (_$, e) => {
    if (seen.refuseClear && e.command === 'clear') throw new Error('busy')
    return (seen.clears.push(e.command), {})
  })
  on('prompt.submit', (_$, e) => (seen.submits.push(e.text), { drop: 'test' }))
  on('command.register', (_$, e) => {
    if (seen.refuse) throw new Error('taken')
    seen.registered.push(JSON.stringify(e))
    return { value: { command: e.name } }
  })
  on('ui.log', (_$, e) => (seen.logs.push(e.text), { value: undefined }))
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

test('a clear with no grant (a tab of another name, or of none) submits nothing', async ($, on) => {
  const { seen, clock } = world(on, [], [])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart(started('clear', 'a'))
  await clock.advance(500)
  await $.classic.SessionStart(started('clear', 'b'))
  await clock.advance(500)
  expect(seen.submits).toEqual([])
  expect(seen.argv).toEqual([
    ['/clone/dev/board-window/target/release/prw-dev', 'settle', 'resume', '/clone/dev', 'a'],
    ['/clone/dev/board-window/target/release/prw-dev', 'settle', 'resume', '/clone/dev', 'b'],
  ])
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

test('an interactive start registers /topics, immediate, after the rest', async ($, on) => {
  const { seen } = world(on, [])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  expect(seen.registered).toEqual([
    JSON.stringify({ name: 'topics', description: 'List the topics in ~/.pr-watch-dev/topics; /topics open leaves out the closed ones', immediate: true }),
  ])
})

test('a taken name for /topics does not break the start', async ($, on) => {
  const { seen } = world(on, ['clear\n'])
  seen.refuse = true
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  expect(seen.argv).toEqual([['/clone/dev/board-window/target/release/prw-dev', 'settle', 'stop', '/clone/dev']])
})

test('not interactive registers no /topics', async ($, on) => {
  const { seen } = world(on, [])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: false })
  expect(seen.registered).toEqual([])
})

test('/topics returns the list as one text block, never log lines', async ($, on) => {
  const list = 'Open (1)\n\nb \u00b7 waiting\nSecond.\n\nClosed (1): c'
  const { seen } = world(on, [list + '\n'])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  expect(await $.command.run({ command: 'topics', args: '' } as never)).toEqual({ text: list })
  expect(seen.argv).toEqual([['/clone/dev/board-window/target/release/prw-dev', 'topics', 'list', '/clone/dev']])
  expect(seen.logs).toEqual([])
  expect(seen.clears).toEqual([])
})

test('/topics with no built program says so in its text', async ($, on) => {
  const { seen } = world(on, [])
  seen.noProgram = true
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  expect(await $.command.run({ command: 'topics', args: '' } as never)).toEqual({
    text: 'topics: prw-dev is not built (run cargo build --release --manifest-path dev/board-window/Cargo.toml)',
  })
})

test('/topics open asks prw-dev for the topics that are not closed only', async ($, on) => {
  const { seen } = world(on, ['Open (1)\n\nb · waiting\nSecond.\n'])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.command.run({ command: 'topics', args: ' open ' } as never)
  expect(seen.argv).toEqual([['/clone/dev/board-window/target/release/prw-dev', 'topics', 'list', '/clone/dev', 'open']])
})

test('a printed settle runs /settle once', async ($, on) => {
  const { seen, clock } = world(on, ['settle\n'])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  expect(seen.clears).toEqual([])
  await clock.advance(500)
  expect(seen.clears).toEqual(['settle'])
  expect(seen.submits).toEqual([])
})

test('a printed settle asks again at the next reply end, not at the end of its own /settle turn', async ($, on) => {
  const { seen, clock } = world(on, ['settle\n', 'settle\n', 'settle\n'])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  for (let i = 0; i < 3; i++) {
    await $.turn.complete(turn)
    await clock.advance(500)
  }
  expect(seen.clears).toEqual(['settle', 'settle'])
})

test('a printed clear submits nothing', async ($, on) => {
  const { seen, clock } = world(on, ['clear\n'])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.clears).toEqual(['clear'])
  expect(seen.submits).toEqual([])
})

test('no print or no program submits nothing', async ($, on) => {
  const { seen, clock } = world(on, [''])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.submits).toEqual([])
  expect(seen.clears).toEqual([])
  seen.noProgram = true
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.submits).toEqual([])
  expect(seen.clears).toEqual([])
})

test("the start's title reaches settle stop", async ($, on) => {
  const { seen, clock } = world(on, [''])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart({ session_id: 's', source: 'startup', session_title: 'pr-watch-dev', transcript_path: '/t' } as never)
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.stdin).toEqual([JSON.stringify({ session_title: 'pr-watch-dev', transcript_path: '/t' })])
})

test('a turn with no start seen (a reload) sends the session id to settle stop', async ($, on) => {
  const { seen, clock } = world(on, [''])
  on('session.id', () => ({ value: 'sid' }))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.stdin).toEqual([JSON.stringify({ session_id: 'sid' })])
})

const asked = (seen: { argv: string[][] }, word: string) => seen.argv.filter((a) => a[2] === word).length
const begun = { text: 'a prompt', turnId: 't2' } as never

test('a /clear still waiting behind a turn is not asked twice, and two clear starts in a row give one resume', async ($, on) => {
  const { seen, clock } = world(on, ['clear\n', 'clear\n'])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.clears).toEqual(['clear'])
  await $.turn.complete(turn) // the /clear still waits behind the turn that has just ended
  await clock.advance(500)
  expect(seen.clears).toEqual(['clear'])
  expect(asked(seen, 'stop')).toBe(1)
  await $.classic.SessionStart(started('clear', 'a'))
  await $.classic.SessionStart(started('clear', 'b'))
  await clock.advance(500)
  expect(seen.submits).toEqual(['resume'])
})

test('a refused /clear drops the wait: the next reply end asks again', async ($, on) => {
  const { seen, clock } = world(on, ['clear\n', 'clear\n'])
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  seen.refuseClear = true
  await $.turn.complete(turn)
  await clock.advance(500)
  seen.refuseClear = false
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(asked(seen, 'stop')).toBe(2)
  expect(seen.clears).toEqual(['clear'])
})

test('a clear start drops the wait: the next reply end asks again', async ($, on) => {
  const { seen, clock } = world(on, ['clear\n', ''])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  await clock.advance(500)
  await $.classic.SessionStart(started('clear', 'a'))
  await $.turn.complete(turn)
  expect(asked(seen, 'stop')).toBe(2)
})

test('a turn that starts inside the wait cancels the resume', async ($, on) => {
  const { seen, clock } = world(on, [])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart(started('clear', 'a'))
  await $.turn.start(begun)
  await clock.advance(500)
  expect(seen.submits).toEqual([])
  expect(asked(seen, 'resume')).toBe(0)
})

test('a turn that starts while resume is being asked for cancels it', async ($, on) => {
  const { seen, clock } = world(on, [])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart(started('clear', 'a'))
  seen.during = () => $.turn.start(begun)
  await clock.advance(500)
  expect(seen.submits).toEqual([])
})

const report = { text: 'an agent report', wait: false, origin: { kind: 'task-notification' } } as never

test('a task report submitted inside the wait cancels the resume', async ($, on) => {
  const { seen, clock } = world(on, [])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart(started('clear', 'a'))
  await $.prompt.submit(report)
  await clock.advance(500)
  expect(seen.submits).toEqual(['an agent report'])
  expect(asked(seen, 'resume')).toBe(0)
})

test('a report submitted while resume is being asked for cancels it', async ($, on) => {
  const { seen, clock } = world(on, [])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart(started('clear', 'a'))
  seen.during = () => $.prompt.submit(report)
  await clock.advance(500)
  expect(seen.submits).toEqual(['an agent report'])
})

test('a timer from before the clear does not fire after it', async ($, on) => {
  const { seen, clock } = world(on, ['clear\n', 'settle\n'])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.turn.complete(turn)
  await $.classic.SessionStart(started('clear', 'a'))
  await $.turn.complete(turn)
  await $.classic.SessionStart(started('clear', 'b'))
  await clock.advance(500)
  expect(seen.clears).toEqual([])
  expect(seen.submits).toEqual(['resume'])
})

test('a resume that finds another clear waiting sends nothing; that clear\'s start sends its own', async ($, on) => {
  const { seen, clock } = world(on, ['clear\n'])
  on('classic.SessionStart', () => ({}))
  await $.session.start({ cwd: '/clone', surface: null, isInteractive: true })
  await $.classic.SessionStart(started('clear', 'a'))
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.submits).toEqual([])
  await $.classic.SessionStart(started('clear', 'b'))
  await clock.advance(500)
  expect(seen.submits).toEqual(['resume'])
})
