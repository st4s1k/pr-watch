// The ticket-settle mod through the engine: stubs stand for the environment, the tool registration, /clear and the
// submit; a mock clock moves the waits. Registered before the first $ call.
import type { On } from 'claude-code'
import { expect, mock, test } from 'claude-code/testing'
import { parse, resumeText } from '../hooks/resume.ts'

const TOOL = 'mcp__ticket-settle__clear'
const turn = { answer: '', durationMs: 1, isAborted: false, turnId: 't', reason: 'answer' } as never
const started = (source: string) => ({ session_id: 's', source }) as never
const call = (input: object) => ({ tool: TOOL, ...input }) as never

function world(on: On, env?: string) {
  const seen = { runs: [] as { command: string; args?: string }[], registered: [] as string[], files: new Set<string>(), clears: [] as string[], submits: [] as string[], tools: [] as string[], logs: [] as string[], failClear: false, refuseTool: false }
  on('session.start', (_$, e) => ({ cwd: e.cwd }))
  on('turn.complete', () => ({ text: '' }))
  on('classic.SessionStart', () => ({}))
  on('tool.register', (_$, e) => {
    if (seen.refuseTool) throw new Error('taken')
    seen.tools.push(e.name)
    return { value: undefined } as never
  })
  on('env.get', (_$, e) => ({ value: e.name === 'HOME' ? '/home' : env }) as never)
  on('session.root', () => ({ value: '/svc' }) as never)
  on('fs.exists', (_$, e) => ({ value: seen.files.has(e.path) }) as never)
  on('command.register', (_$, e) => (seen.registered.push(e.name), { value: { command: e.name } }) as never)
  on('command.run', (_$, e) => {
    seen.runs.push({ command: e.command, args: e.args })
    if (seen.failClear) throw new Error('refused')
    if (e.command === 'clear') seen.clears.push(e.command)
    return {}
  })
  on('prompt.submit', (_$, e) => (seen.submits.push(e.text), { drop: 'test' }))
  on('ui.log', (_$, e) => (seen.logs.push(e.text), { value: undefined }))
  return { seen, clock: mock.clock(on) }
}
type Engine = Parameters<Extract<Parameters<typeof test>[1], (...a: never[]) => unknown>>[0]
const start = ($: Engine, isInteractive = true) =>
  $.session.start({ cwd: '/svc', surface: null, isInteractive })

test('parse takes a key and a name, and says what is missing', () => {
  expect(parse({ key: ' abc-123 ', name: 'ABC-7-acme-invoices' })).toEqual({ key: 'ABC-123', name: 'ABC-7-acme-invoices' })
  expect(parse({ key: 'nope', name: 'x' })).toBe('Give a ticket key, such as ABC-123.')
  expect(parse({ key: 'ABC-1', name: 'a b; rm' })).toBe('Give the hand-over name, such as ABC-7-acme-invoices.')
  expect(parse({ key: 'ABC-1' })).toBe('Give the hand-over name, such as ABC-7-acme-invoices.')
})

test('the resume prompt names the ticket and the section, and never starts with a slash', () => {
  const text = resumeText({ key: 'ABC-123', name: 'ABC-7-acme-invoices' })
  expect(text).toContain('Resume ABC-123.')
  expect(text).toContain('Settle section')
  expect(text).not.toMatch(/Resume </)
  expect(text).toContain('"## Hand-over ABC-7-acme-invoices"')
  expect(text.startsWith('/')).toBe(false)
})

test('an interactive session with no PR Watch marker gets the tool', async ($, on) => {
  const { seen } = world(on)
  await start($)
  expect(seen.tools).toEqual(['clear'])
})

test('a session PR Watch started gets no tool and the call is refused', async ($, on) => {
  const { seen, clock } = world(on, 'review-ABC-1')
  await start($)
  expect(seen.tools).toEqual([])
  const r = await $.tool.call(call({ key: 'ABC-1', name: 'ABC-1-svc' }))
  expect(JSON.stringify(r)).toContain('not available')
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.clears).toEqual([])
})

test('a session that is not interactive gets no tool', async ($, on) => {
  const { seen } = world(on)
  await start($, false)
  expect(seen.tools).toEqual([])
})

test('the tool arms; the turn end clears after a wait; the start after the clear submits the resume once', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  const r = await $.tool.call(call({ key: 'abc-123', name: 'ABC-7-acme-invoices' }))
  expect(JSON.stringify(r)).toContain('Clear armed for ABC-123')
  expect(seen.clears).toEqual([])
  await $.turn.complete(turn)
  expect(seen.clears).toEqual([])
  await clock.advance(500)
  expect(seen.clears).toEqual(['clear'])
  await $.classic.SessionStart(started('clear'))
  await clock.advance(500)
  expect(seen.submits).toEqual([resumeText({ key: 'ABC-123', name: 'ABC-7-acme-invoices' })])
  await $.classic.SessionStart(started('clear'))
  await clock.advance(500)
  expect(seen.submits.length).toBe(1)
})

test('without the tool call a turn end clears nothing, and a user\'s own clear resumes nothing', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  await $.turn.complete(turn)
  await $.classic.SessionStart(started('clear'))
  await clock.advance(1000)
  expect(seen.clears).toEqual([])
  expect(seen.submits).toEqual([])
})

test('a subagent turn or an Esc does not take the flag', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  await $.tool.call(call({ key: 'ABC-1', name: 'ABC-1-svc' }))
  await $.turn.complete({ ...(turn as object), agentId: 'a' } as never)
  await $.turn.complete({ ...(turn as object), isAborted: true } as never)
  await clock.advance(500)
  expect(seen.clears).toEqual([])
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.clears).toEqual(['clear'])
})

test('a bad key arms nothing', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  const r = await $.tool.call(call({ key: 'x', name: 'ABC-1-svc' }))
  expect(JSON.stringify(r)).toContain('Give a ticket key')
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.clears).toEqual([])
})

test('a refused clear leaves nothing for a later clear to resume', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  seen.failClear = true
  await $.tool.call(call({ key: 'ABC-1', name: 'ABC-1-svc' }))
  await $.turn.complete(turn)
  await clock.advance(500)
  await $.classic.SessionStart(started('clear'))
  await clock.advance(500)
  expect(seen.submits).toEqual([])
})

test('a clear that never happened is forgotten after the stale wait', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  await $.tool.call(call({ key: 'ABC-1', name: 'ABC-1-svc' }))
  await $.turn.complete(turn)
  await clock.advance(20000)
  await $.classic.SessionStart(started('clear'))
  await clock.advance(500)
  expect(seen.submits).toEqual([])
})

test('a tool the engine refuses to add is logged and the call is refused', async ($, on) => {
  const { seen } = world(on)
  seen.refuseTool = true
  await start($)
  expect(seen.logs[0]).toContain('the clear tool was not added')
  expect(JSON.stringify(await $.tool.call(call({ key: 'ABC-1', name: 'ABC-1-svc' })))).toContain('not available')
})

test('an interactive session with no project settle skill gets /settle once', async ($, on) => {
  const { seen } = world(on)
  await start($)
  expect(seen.registered).toEqual(['settle'])
})

test('a folder with a project skill named settle gets no /settle, the root too', async ($, on) => {
  const { seen } = world(on)
  seen.files.add('/svc/.claude/skills/settle')
  await start($)
  expect(seen.registered).toEqual([])
  expect(seen.tools).toEqual(['clear'])
})

test('a project settle skill at the repo root keeps the name for a subfolder', async ($, on) => {
  const { seen } = world(on)
  seen.files.add('/svc/.claude/skills/settle')
  await $.session.start({ cwd: '/svc/sub', surface: null, isInteractive: true })
  expect(seen.registered).toEqual([])
})

test('a session PR Watch started, or not interactive, gets no /settle', async ($, on) => {
  const a = world(on, 'build-ZZZ-1')
  await start($)
  expect(a.seen.registered).toEqual([])
})

test('/settle runs the team ticket-workflow when there is one, from a timer, and answers with nothing', async ($, on) => {
  const { seen, clock } = world(on)
  seen.files.add('/home/.claude/skills/ticket-workflow/SKILL.md')
  await start($)
  expect(await $.command.run({ command: 'settle', args: '' } as never)).toEqual({})
  expect(seen.runs).toEqual([])
  await clock.advance(5)
  expect(seen.runs.map((r) => r.command)).toEqual(['ticket-workflow'])
  expect(seen.runs[0]?.args).toContain('Settle')
})

test('/settle runs prw-ticket-workflow when the team skill is not there', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  await $.command.run({ command: 'settle', args: '' } as never)
  await clock.advance(5)
  expect(seen.runs.map((r) => r.command)).toEqual(['prw-ticket-workflow'])
})

test('/settle goes on to the project\'s own settle skill and runs no ticket workflow', async ($, on) => {
  const { seen, clock } = world(on)
  seen.files.add('/svc/.claude/skills/settle')
  await start($)
  await $.command.run({ command: 'settle', args: '' } as never)
  await clock.advance(5)
  expect(seen.runs).toEqual([{ command: 'settle', args: '' }])
})

test('/settle still runs the ticket workflow in a folder with no project settle skill', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  await $.command.run({ command: 'settle', args: '' } as never)
  await clock.advance(5)
  expect(seen.runs.map((r) => r.command)).toEqual(['prw-ticket-workflow'])
})
