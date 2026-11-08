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
  const seen = { clears: [] as string[], submits: [] as string[], tools: [] as string[], logs: [] as string[], failClear: false, refuseTool: false }
  on('session.start', (_$, e) => ({ cwd: e.cwd }))
  on('turn.complete', () => ({ text: '' }))
  on('classic.SessionStart', () => ({}))
  on('env.get', () => ({ value: env }) as never)
  on('tool.register', (_$, e) => {
    if (seen.refuseTool) throw new Error('taken')
    seen.tools.push(e.name)
    return { value: undefined } as never
  })
  on('command.run', (_$, e) => {
    if (seen.failClear) throw new Error('refused')
    seen.clears.push(e.command)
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
