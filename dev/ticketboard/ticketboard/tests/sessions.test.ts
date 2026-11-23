// The Sessions card's closed-terminals line. Which sessions run is the program's rule (crates/ticketboard sessions.rs),
// agreed with pr-watch-dev 2026-10-10. The maintainer: "ticketboard shows 22 sessions in the session view, kinda useless,
// some of them are obsolete, some of them have duplicate names"
import { expect, test } from 'claude-code/testing'
import { allRows, board, innerWidth, rowWidth } from '../hooks/lines.ts'
import { BOARD, said } from './kit.ts'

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
