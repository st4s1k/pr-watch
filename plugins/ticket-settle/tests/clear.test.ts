// The ticket-settle mod through the engine: stubs stand for the environment, the tool registration, /clear and the
// submit; a mock clock moves the waits. Registered before the first $ call.
import type { On } from 'claude-code'
import { expect, mock, test } from 'claude-code/testing'
import { parse, resumeText } from '../hooks/resume.ts'

const TOOL = 'mcp__ticket-settle__clear'
const turn = { answer: '', durationMs: 1, isAborted: false, turnId: 't', reason: 'answer' } as never
const PROJECTS = '/home/.claude/projects'
const FILE = PROJECTS + '/-svc/handover-x.md'
const started = (source: string) => ({ session_id: 's', source, transcript_path: PROJECTS + '/-svc/s.jsonl' }) as never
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
  on('fs.stat', (_$, e) => {
    if (!seen.files.has(e.path)) throw new Error('ENOENT')
    return { value: { kind: 'file', size: 0, mtimeMs: 0, isLink: false, realPath: e.path } } as never
  })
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

test('an interactive session with no project skills gets /settle and /handover once each', async ($, on) => {
  const { seen } = world(on)
  await start($)
  expect(seen.registered).toEqual(['settle', 'handover'])
})

test('a project handover skill keeps /handover and the mod still adds /settle', async ($, on) => {
  const { seen, clock } = world(on)
  seen.files.add('/svc/.claude/skills/handover')
  await start($)
  expect(seen.registered).toEqual(['settle'])
  await $.command.run({ command: 'handover', args: '' } as never)
  await clock.advance(5)
  expect(seen.runs).toEqual([{ command: 'handover', args: '' }])
})

test('a project settle skill keeps /settle and the mod still adds /handover', async ($, on) => {
  const { seen } = world(on)
  seen.files.add('/svc/.claude/skills/settle')
  await start($)
  expect(seen.registered).toEqual(['handover'])
})

test('a folder with a project skill named settle gets no /settle, the root too', async ($, on) => {
  const { seen } = world(on)
  seen.files.add('/svc/.claude/skills/settle')
  await start($)
  expect(seen.registered).toEqual(['handover'])
  expect(seen.tools).toEqual(['clear'])
})

test('a project settle skill at the repo root keeps the name for a subfolder', async ($, on) => {
  const { seen } = world(on)
  seen.files.add('/svc/.claude/skills/settle')
  await $.session.start({ cwd: '/svc/sub', surface: null, isInteractive: true })
  expect(seen.registered).toEqual(['handover'])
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

test('/handover runs the team ticket-workflow from a timer and its args name the no-ticket part', async ($, on) => {
  const { seen, clock } = world(on)
  seen.files.add('/home/.claude/skills/ticket-workflow/SKILL.md')
  await start($)
  expect(await $.command.run({ command: 'handover', args: '' } as never)).toEqual({})
  expect(seen.runs).toEqual([])
  await clock.advance(5)
  expect(seen.runs.map((r) => r.command)).toEqual(['ticket-workflow'])
  expect(seen.runs[0]?.args).toContain('/handover')
  expect(seen.runs[0]?.args).toContain('With no ticket')
  expect(seen.runs[0]?.args).toContain('prw-ticket-workflow')
})

test('/handover runs prw-ticket-workflow when the team skill is not there', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  await $.command.run({ command: 'handover', args: '' } as never)
  await clock.advance(5)
  expect(seen.runs.map((r) => r.command)).toEqual(['prw-ticket-workflow'])
})

test('/handover args name the session\'s project folder', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  await $.classic.SessionStart(started('startup'))
  await $.command.run({ command: 'handover', args: '' } as never)
  await clock.advance(5)
  expect(seen.runs[0]?.args).toContain(PROJECTS + '/-svc')
})

test('/settle args say what to do with and without a ticket', async ($, on) => {
  const { seen, clock } = world(on)
  await start($)
  await $.command.run({ command: 'settle', args: '' } as never)
  await clock.advance(5)
  expect(seen.runs[0]?.args).toContain('Settle section')
  expect(seen.runs[0]?.args).toContain('With no ticket')
})

test('a hand-over file under ~/.claude/projects arms the clear and the resume names it', async ($, on) => {
  const { seen, clock } = world(on)
  seen.files.add(PROJECTS)
  seen.files.add(FILE)
  await start($)
  expect(JSON.stringify(await $.tool.call(call({ file: FILE })))).toContain('Clear armed for ' + FILE)
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.clears).toEqual(['clear'])
  await $.classic.SessionStart(started('clear'))
  await clock.advance(500)
  expect(seen.submits.length).toBe(1)
  expect(seen.submits[0]).toContain(FILE)
  expect(seen.submits[0]?.startsWith('Resume')).toBe(true)
  expect(seen.submits[0]).not.toMatch(/Resume </)
})

test('a file outside ~/.claude/projects, or one that does not exist, arms nothing', async ($, on) => {
  const { seen, clock } = world(on)
  seen.files.add(PROJECTS)
  seen.files.add('/svc/handover-x.md')
  await start($)
  for (const file of ['/svc/handover-x.md', FILE]) {
    expect(JSON.stringify(await $.tool.call(call({ file })))).toContain('must exist under ~/.claude/projects/')
  }
  await $.turn.complete(turn)
  await clock.advance(500)
  expect(seen.clears).toEqual([])
})

test('parse takes a file and refuses a relative path, .. or another ending', () => {
  expect(parse({ file: ' ' + FILE + ' ' })).toEqual({ file: FILE })
  const refused = 'Give the hand-over file: an absolute path under ~/.claude/projects/, ending in .md.'
  for (const file of ['handover-x.md', PROJECTS + '/../x.md', PROJECTS + '/./x.md', PROJECTS + '/-svc/x.txt']) {
    expect(parse({ file })).toBe(refused)
  }
})

test('a session PR Watch started gets no /handover', async ($, on) => {
  const { seen } = world(on, 'build-ZZZ-1')
  await start($)
  expect(seen.registered).toEqual([])
})

test('a session that is not interactive gets no /handover', async ($, on) => {
  const { seen } = world(on)
  await start($, false)
  expect(seen.registered).toEqual([])
})
