// What the reader's tests share: the board read from the fixture (read.py's tests' `board()`), and its edits
import { expect } from 'claude-code/testing'
import { build } from '../hooks/reader/build.ts'
import type { Ref } from '../hooks/reader/chans.ts'
import type { BoardData, Data } from '../hooks/model.ts'
import { CWD, FakeFacts, TICKETS, type FactsFile } from './fakefacts.ts'

export { CWD, FakeFacts, TICKETS }
export const FAKE = new FakeFacts()
export const STORY = TICKETS + '/acme-invoices/ABC-100'
export const WORK = STORY + '/WORK.md'
export const CHANNEL = STORY + '/CHANNEL-INVOICES-PLATFORM.md'
// A new ticket: on main, no branches, no PRs
export const NEW_TICKET = FAKE.with({ head: 'main', local: ['main'], refs: { 'acme-invoices': ['main'] }, prs: {}, runs: {} })

type Opts = { key?: string; facts?: FakeFacts; joined?: Ref[]; state?: string; jiraSeen?: Record<string, string> | null; tickets?: string }
export const read = (o: Opts = {}): Promise<Data> => build(o.facts || FAKE, {
  cwd: CWD, key: o.key || '', tickets: o.tickets || TICKETS, state: o.state || '', joined: o.joined || [], jiraSeen: o.jiraSeen ?? null, now: '12:52',
})
// The board, which must be one (a story was found)
export async function board(o: Opts = {}): Promise<BoardData> {
  const d = await read(o)
  if (!d.ok) throw new Error('no board: ' + d.why)
  return d
}
export const facts = (changes: Partial<FactsFile>) => FAKE.with(changes)
export const sub = (b: BoardData, key: string) => {
  const s = b.subtasks.find((x) => x.key === key)
  if (!s) throw new Error('no subtask ' + key)
  return s
}

// WORK.md with every `old` replaced by `now`, each `old` there first (read.py's tests' `edited`)
export function edited(...pairs: [string, string][]): FakeFacts {
  return FAKE.edit(WORK, (text) => pairs.reduce((t, [old, now]) => {
    expect(t.includes(old)).toBe(true)
    return t.split(old).join(now)
  }, text))
}
