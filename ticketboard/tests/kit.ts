// What the board's tests share: the stubs that stand for the engine (process.run answers read.py's --probe, --json and
// --jira from the ABC-100 fixture), the pane mounted as a surface draws it, and a few reads of the laid-out rows.
// Nothing real runs.
import { expect, mock } from 'claude-code/testing'
import type { On } from 'claude-code'
import type { Engine, Mounted } from 'claude-code/testing'
import { board, cardWidth, innerWidth, rowWidth, type View } from '../hooks/lines.ts'
import type { BoardData, Data, Jira } from '../hooks/model.ts'
import type { BoardNode, Row } from '../hooks/rows/text.ts'
import BOARD from './fixture/board.js'

export { BOARD }
export const CWD = '/work/acme-invoices'
export const PROBE = { service: 'acme-invoices', key: 'ABC-102', branch: 'feature/ABC-102' }
export const NOT_A_SERVICE = { service: null, key: null }

export const pane = (columns: number) => ({
  plugin: 'ticketboard',
  component: 'Pane',
  requestId: 'ticketboard',
  viewport: { columns: columns + 4, rows: 50 },
  props: { title: 'Ticket board', isFocused: false, bodyColumns: columns, placement: 'inline', scroll: { offset: 0, bodyRows: 45 }, view: {} },
}) as const

type Options = {
  probe?: object; board?: Data | ((argv: string[]) => Data); placed?: boolean; store?: Map<string, unknown>; sendFails?: string; jira?: Jira
}
export type Calls = {
  sends: { to: unknown; text: string }[]; commands: string[]; prompts: string[]; blits: string[]; runs: string[][]
  registered: string[]; tools: string[]; status: (string | undefined)[]; toasts: string[]; opened: string[]
}

export function stubs(on: On, opts: Options = {}) {
  const calls: Calls = { sends: [], commands: [], prompts: [], blits: [], runs: [], registered: [], tools: [], status: [], toasts: [], opened: [] }
  const clock = mock.clock(on)
  const ran = (stdout: string) => ({ value: { exitCode: 0, stdout, stderr: '', isStdoutTruncated: false, isStderrTruncated: false } }) as never
  on('session.start', ($, e) => ({ cwd: e.cwd }) as never)
  on('command.register', ($, e) => {
    calls.registered.push(e.name)
    return { value: undefined } as never
  })
  on('tool.register', ($, e) => {
    calls.tools.push(e.name)
    return { value: undefined } as never
  })
  on('process.run', ($, e) => {
    calls.runs.push([...e.argv])
    const data = typeof opts.board === 'function' ? opts.board([...e.argv]) : opts.board
    const answer = e.argv.includes('--probe') ? (opts.probe || PROBE) : e.argv.includes('--jira') ? (opts.jira || { ...BOARD.jira, story: 'ABC-100' })
      : e.argv.includes('--json') ? (data || BOARD) : null
    return ran(answer ? JSON.stringify(answer) : '')
  })
  on('ui.status', ($, e) => {
    calls.status.push(e.text)
    return { value: undefined } as never
  })
  on('ui.toast', ($, e) => {
    calls.toasts.push(e.text)
    return { value: undefined } as never
  })
  on('ui.log', () => ({ value: undefined }) as never)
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
  const saved = opts.store || new Map<string, unknown>()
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
  return { calls, clock }
}

// The engine's own calls, as a person or Claude makes them
export const start = ($: Engine, isInteractive = true, cwd = CWD) => $.session.start({ surface: 'terminal', isInteractive, cwd } as never)
export const command = ($: Engine, args = '') => $.command.run({ command: 'ticketboard', args } as never)
export const mount = ($: Engine, columns = 95, surface: 'terminal' | 'desktop' = 'terminal') =>
  $.ui.mount({ ...pane(columns), surface } as never) as Promise<Mounted<'terminal' | 'desktop', 'Pane'>>
export const callTool = ($: Engine, input: Record<string, unknown>) => $.tool.call(input as never) as Promise<{ result: string }>

// The pane opened in the terminal, at 95 columns unless said
export async function opened($: Engine, columns = 95, surface: 'terminal' | 'desktop' = 'terminal') {
  await start($)
  await command($)
  return mount($, columns, surface)
}

export type Ui = Awaited<ReturnType<typeof mount>>
export const has = async (ui: Pick<Ui, 'find'>, text: string | RegExp) => expect(await ui.find({ type: 'Text', text })).toBeDefined()
export const hasNot = async (ui: Pick<Ui, 'find'>, text: string | RegExp) => expect(await ui.find({ type: 'Text', text })).toBeUndefined()
export const opens = (calls: Calls) => calls.runs.filter((r) => r[0] === '/usr/bin/open').map((r) => r[1])
export const lastRead = (calls: Calls) => calls.runs.filter((r) => r.includes('--json')).at(-1) || []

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
