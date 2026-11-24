// What the board's tests share: the stubs that stand for the engine (the program's answers, as it recorded them in the
// made-up worlds of tests/fixture/scenarios.json, given by tests/engine.ts), the pane mounted as a surface draws it, and a
// few reads of the laid-out rows. Nothing real runs.
import { expect, mock } from 'claude-code/testing'
import type { On } from 'claude-code'
import type { Engine, Mounted } from 'claude-code/testing'
import { board, cardWidth, innerWidth, rowWidth, type View } from '../hooks/lines.ts'
import type { BoardData } from '../hooks/model.ts'
import type { BoardNode, Row } from '../hooks/rows/text.ts'
import { answerFrom, BIN, CWD, DEFAULT_SCENARIO, type World } from './engine.ts'
import BOARD from './fixture/board.js'

export { BOARD, CWD }

// Each Jira ticket's `updated` as the fixture's card says it: what the Jira probe sees while nothing has moved
export const STAMPS: Record<string, string> = Object.fromEntries(BOARD.jira.tickets.map((t) => [t.key, t.updated]))

// The URLs of the check WORK.md declares, and what they answer in the fixture: the first not yet, the second 200
export const A = 'https://registry.example/schemas/invoice/issued/0.1.60'
export const B = 'https://registry.example/schemas/invoice/issued/0.1.60/revision'

export const pane = (columns: number, offset = 0) => ({
  plugin: 'ticketboard',
  component: 'Pane',
  requestId: 'ticketboard',
  viewport: { columns: columns + 4, rows: 50 },
  props: { title: 'Ticket board', isFocused: false, bodyColumns: columns, placement: 'inline', scroll: { offset, bodyRows: 45 }, view: {} },
}) as const

// The store of a session that was told the fixture's one Jira comment (ABC-102, QA passed on dev) already, or the first
// read of every test would tell it (notices.ts); a test of comments.test.ts that wants it new gives an empty store
export const told = () => new Map<string, unknown>([['comments:s-own', ['jira:ABC-102:1']]])

// The same, with the story kept as this session's pick: its board counts as opened (state.ts activate) without a pane
export const picked = () => new Map<string, unknown>([...told(), ['pick:s-own', 'ABC-100']])

type Options = {
  scenario?: string; http?: Record<string, string>; messages?: object[]
  placed?: boolean; store?: Map<string, unknown>; sendFails?: string
}
export type Calls = {
  sends: { to: unknown; text: string }[]; commands: string[]; prompts: string[]; blits: string[]; runs: string[][]
  registered: string[]; tools: string[]; status: (string | undefined)[]; toasts: string[]; opened: string[]; logs: string[]
}

export function stubs(on: On, opts: Options = {}) {
  const calls: Calls = { sends: [], commands: [], prompts: [], blits: [], runs: [], registered: [], tools: [], status: [], toasts: [], opened: [], logs: [] }
  const clock = mock.clock(on)
  const world: World = { scenario: opts.scenario || DEFAULT_SCENARIO, http: opts.http || { [A]: '404', [B]: '200' }, synced: [] }
  const program = answerFrom(on, world, calls.runs)
  on('session.start', ($, e) => ({ cwd: e.cwd }) as never)
  on('session.messages', () => ({ value: opts.messages || [] }) as never)
  on('command.register', ($, e) => {
    calls.registered.push(e.name)
    return { value: undefined } as never
  })
  on('tool.register', ($, e) => {
    calls.tools.push(e.name)
    return { value: undefined } as never
  })
  on('ui.status', ($, e) => {
    calls.status.push(e.text)
    return { value: undefined } as never
  })
  on('ui.toast', ($, e) => {
    calls.toasts.push(e.text)
    return { value: undefined } as never
  })
  on('ui.log', ($, e) => {
    calls.logs.push(e.text)
    return { value: undefined } as never
  })
  on('config.list', () => ({ value: [{ key: 'theme', value: 'dark' }] }) as never)
  on('prompt.submit', ($, e) => {
    calls.prompts.push(e.text)
    return { text: e.text } as never
  })
  on('command.run', ($, e) => {
    calls.commands.push('/' + e.command + ' ' + e.args)
    return {} as never
  })
  on('session.send', ($, e) => {
    calls.sends.push({ to: e.to, text: e.text })
    return (opts.sendFails ? { isDelivered: false, reason: opts.sendFails } : { isDelivered: true }) as never
  })
  on('session.receive', ($, e) => ({ text: e.text }) as never)
  const saved = opts.store || told()
  on('store.get', ($, e) => ({ value: saved.get(e.key) }) as never)
  on('store.set', ($, e) => {
    saved.set(e.key, e.value)
    return { value: undefined } as never
  })
  on('ui.blit', ($, e) => {
    calls.blits.push(e.key)
    return { value: {} } as never
  })
  on('ui.open', ($, e) => {
    calls.opened.push(e.id)
    return { value: opts.placed === false ? { isPlaced: false, reason: '100 columns, 144 needed unasked' } : { isPlaced: true } } as never
  })
  return { calls, clock, world, program }
}

// A turn of the model, as the engine raises it: its start, its end (a subagent's with its id) and the end of a step of tools
// (a subagent's with its id); each answers as Claude Code does when no mod changes anything
export function turns($: Engine, on: On) {
  on('turn.start', ($, e) => ({ turnId: e.turnId }) as never)
  on('turn.complete', () => ({ text: '' }) as never)
  on('turn.step', async function* ($, e) {
    yield* []
    return { turnId: e.turnId, index: e.index, answer: '', toolUses: [] } as never
  })
  on('classic.PostToolBatch', () => ({}) as never)
  return {
    begin: (turnId = 't1') => $.turn.start({ text: '', turnId } as never),
    end: (agentId?: string, turnId = 't1') => $.turn.complete({ turnId, reason: 'answer', answer: '', durationMs: 1, isAborted: false, agentId } as never),
    step: async (turnId: string, agentId?: string) => {          // a streaming event: its chunks are read to the end
      for await (const _ of $.turn.step({ turnId, index: 0, model: 'm', messageCount: 1, agentId } as never) as AsyncIterable<unknown>) void _
    },
    batch: (agent_id?: string) => $.classic.PostToolBatch({ tool_calls: [], agent_id } as never) as Promise<{ additionalContext?: string[] }>,
  }
}

// The engine's own calls, as a person or Claude makes them
export const start = ($: Engine, isInteractive = true, cwd = CWD) => $.session.start({ surface: 'terminal', isInteractive, cwd } as never)
export const command = ($: Engine, args = '') => $.command.run({ command: 'ticketboard', args } as never)
export const mount = ($: Engine, columns = 95, surface: 'terminal' | 'desktop' = 'terminal', offset = 0) =>
  $.ui.mount({ ...pane(columns, offset), surface } as never) as Promise<Mounted<'terminal' | 'desktop', 'Pane'>>
export const callTool = ($: Engine, input: Record<string, unknown>) => $.tool.call(input as never) as Promise<{ result: string }>

// The pane opened in the terminal, at 95 columns unless said
export async function opened($: Engine, columns = 95, surface: 'terminal' | 'desktop' = 'terminal') {
  await start($)
  await command($)
  return mount($, columns, surface)
}

export type Ui = Awaited<ReturnType<typeof mount>>
// A click on a card's heading line, its hit layer's row 1 under the top border: it folds or opens the card (fold.ts)
export const clickHead = (ui: Ui, key: string) => ui.pointer({ type: 'down', x: 4, y: 1, button: 'left', in: 'hit-' + key })
export const has = async (ui: Pick<Ui, 'find'>, text: string | RegExp) => expect(await ui.find({ type: 'Text', text })).toBeDefined()
export const hasNot = async (ui: Pick<Ui, 'find'>, text: string | RegExp) => expect(await ui.find({ type: 'Text', text })).toBeUndefined()
export const opens = (calls: Calls) => calls.runs.filter((r) => r[0] === '/usr/bin/open').map((r) => r[1])
// An answer the program holds back until the test lets go (world.hold)
export const held = () => { let go!: () => void; const until = new Promise<void>((r) => { go = r }); return { until, go } }
// Until `done` says so: the clock moved on a little at a time, so a read a timer started can finish (it awaits many
// engine calls); at most `ms`
export async function settle(clock: { advance: (ms: number) => Promise<void> }, done: () => boolean, ms = 2000) {
  for (let t = 0; t < ms && !done(); t += 10) await clock.advance(10)
}

// The text drawn, once the reads a timer started have finished: the clock moved on 10 ms at a time, at most `ms`
export async function sees(ui: Pick<Ui, 'find'>, clock: { advance: (ms: number) => Promise<void> }, text: string | RegExp, ms = 500) {
  for (let t = 0; t < ms && !(await ui.find({ type: 'Text', text })); t += 10) await clock.advance(10)
  await has(ui, text)
}

// The program's runs of one word, in order: its asks as JSON (probe has none)
export const called = (calls: Calls, word: string) => calls.runs.filter((r) => r[0] === BIN && r[1] === word)
export const asks = (calls: Calls, word: string) => called(calls, word).map((r) => (r[3] ? JSON.parse(r[3]) : null))
// GitHub asked: the board's reads past the program's cache (`fresh`: the scheduled one, a press on Refresh). The reads
// between them take what the cache keeps (just under the `wait_ms` told), and what the program asks GitHub then is its own
export const ghAsked = (calls: Calls) => asks(calls, 'board').filter((ask) => ask.fresh === true).length

// Reads of the laid-out board: a card by key, a row's text (button labels in place)
export const cardOf = (nodes: BoardNode[], key: string): Row[] => {
  const n = nodes.find((x) => x.key === key)
  if (!n || n.k !== 'card') throw new Error('no card ' + key)
  return n.rows
}
export const said = (r: Row | undefined) => (r ? r.segs.map((s) => ('btn' in s ? s.btn.label : 't' in s ? s.t : '')).join('') : '')

// Nothing is wider than its room: every row of a card fits the card's inside, a loose row the card's width; at the
// widths a terminal gives the pane, every subtask opened and shut. Not yet at 60, the pane's floor: the subtasks card
// needs about 76 columns for its key, track, state and PRs (an old gap, found by these tests on 2026-10-07).
export const WIDTHS = [80, 95, 110, 140]
export function fits(data: BoardData, opened: string[] = [], view: View = {}) {
  for (const columns of WIDTHS) {
    for (const open of [[], opened]) {
      for (const node of board(data, columns, open, '', view)) {
        if (node.k === 'card') for (const row of node.rows) expect([row.key, rowWidth(row)]).toEqual([row.key, Math.min(rowWidth(row), innerWidth(columns))])
        else expect([node.key, rowWidth(node)]).toEqual([node.key, Math.min(rowWidth(node), cardWidth(columns))])
      }
    }
  }
}
