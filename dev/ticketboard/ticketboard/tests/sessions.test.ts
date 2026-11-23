// Which sessions on this Mac run (reader/sessions.ts): one rule with PR Watch and the dev board, agreed with
// pr-watch-dev 2026-10-10. The maintainer: "ticketboard shows 22 sessions in the session view, kinda useless, some of
// them are obsolete, some of them have duplicate names"
import { expect, test } from 'claude-code/testing'
import { allRows, board, innerWidth, rowWidth } from '../hooks/lines.ts'
import { listSessions, psTime, runs, told } from '../hooks/reader/sessions.ts'
import { FakeFacts } from './fakefacts.ts'
import { BOARD, said } from './kit.ts'

const FIXTURE = new FakeFacts()

const AT = 'Fri Oct  9 02:17:24 2026'

test('a session runs while its process is there, not stuck exiting nor a zombie, and is the one that wrote its file', () => {
  expect(psTime(AT)).toBe(Date.UTC(2026, 9, 9, 2, 17, 24))
  expect(psTime('soon')).toBeNull()
  expect(runs({}, { start: AT, stat: 'Ss+' })).toBe(true)
  expect(runs({}, undefined)).toBe(false)                                          // gone
  expect(runs({}, { start: AT, stat: '?Es' })).toBe(false)                         // its IntelliJ tab closed, never reaped
  expect(runs({}, { start: AT, stat: 'Z' })).toBe(false)
  expect(runs({ procStart: 'Thu Oct  8 23:17:24 2026' }, { start: AT, stat: 'S+' })).toBe(true)    // the file's start in UTC
  expect(runs({ procStart: 'Thu Oct  8 23:47:24 2026' }, { start: AT, stat: 'S+' })).toBe(true)    // a half-hour zone
  expect(runs({ procStart: 'Fri Oct  9 02:16:10 2026' }, { start: AT, stat: 'S+' })).toBe(false)   // the pid used again
  expect(runs({ procStart: 'Tue Oct  6 02:17:24 2026' }, { start: AT, stat: 'S+' })).toBe(false)   // days apart
  expect(runs({ procStart: AT }, { start: '', stat: '' })).toBe(true)              // no ps: kill -0 said it is there
})

test('a name that repeats gets its folder\'s part, and with the folder too, when each opened', () => {
  const opened = (h: number, m: number) => new Date(2026, 9, 9, h, m).getTime()
  const named = told([
    { name: 'BIL-013', cwd: '/work/acme-svc-billing', started: opened(2, 17) },
    { name: 'BIL-013', cwd: '/work/acme-platform', started: opened(3, 5) },
    { name: 'PRC-023', cwd: '/work/acme-pricing', started: opened(2, 17) },
    { name: 'PRC-023', cwd: '/work/acme-pricing', started: opened(9, 40) },
    { name: 'tools', cwd: '/work/tools', started: opened(1, 0) },
  ])
  expect(named.map((s) => s.name)).toEqual(['BIL-013 · svc-billing', 'BIL-013 · platform', 'PRC-023 · opened 02:17',
    'PRC-023 · opened 09:40', 'tools'])
})

test('the Sessions card leaves out a session stuck exiting and one whose pid now runs another process', async () => {
  const dir = await FIXTURE.sessionsDir()
  const file = (pid: number, name: string, more: Record<string, unknown> = {}) => [dir + '/' + pid + '.json', JSON.stringify({ pid,
    sessionId: 's-' + pid, cwd: '/work/acme-invoices', kind: 'interactive', entrypoint: 'cli', name, status: 'idle', ...more })]
  const fake = FIXTURE.with({ alive: [...FIXTURE.f.alive!, 401, 403], exiting: [402], starts: { 403: AT } }, Object.fromEntries([
    file(401, 'acme-live'), file(402, 'acme-live'), file(403, 'acme-reused', { procStart: 'Thu Oct  8 11:00:00 2026' })]))
  const [sessions, , closed] = await listSessions(fake, '', new Set())
  expect(sessions.map((s) => s.name).filter((n) => n.startsWith('acme-'))).toEqual(['acme-live'])   // no "opened" to tell it apart
  expect(closed).toBe(1)                                                           // the exiting one; the reused pid is gone
})

test('the card says in one dim line how many closed terminals it hid, and nothing when none', () => {
  const rows = (closed?: number) => allRows(board({ ...BOARD, ...(closed ? { closed_terminals: closed } : {}) }, 95, [], '',
    { fold: { sessions: true } })).filter((r) => r.key.startsWith('sess-'))
  expect(said(rows(16).at(-1))).toBe(' 16 closed terminals hidden: the terminal app keeps them until it quits')
  expect(rows(16).at(-1)!.segs.at(-1)).toMatchObject({ d: true })
  expect(said(rows(1).at(-1))).toBe(' 1 closed terminal hidden: the terminal app keeps it until it quits')
  expect(rows().some((r) => r.key === 'sess-closed')).toBe(false)
  for (const columns of [80, 140]) {
    for (const r of allRows(board({ ...BOARD, closed_terminals: 16 }, columns, [], '', { fold: { sessions: true } }))) expect(rowWidth(r)).toBeLessThan(innerWidth(columns) + 1)
  }
})
