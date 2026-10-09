// How many items each queue card shows (lists.ts), kept in $.state, so a reload of the board keeps it: read as the
// session starts, written after each pick from a card's dropdown (its Select's onSelect, register.tsx, then this hook)
import { atom, read, update } from 'claude-code'
import type { On } from 'claude-code'
import { picksOf } from './lists.ts'
import { board, PANE, view } from './state.ts'

const kept = atom({ plugin: 'devboard', key: 'rows' } as const, {} as Record<string, string>)

export function registerLists(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const out = await next(e)
    if (board.tools) view.picks = picksOf(await read($, kept))   // only where the board runs (register.tsx sets it)
    return out
  })
  on('ui.select', { element: /^rows-/ }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await update($, kept, () => ({ ...view.picks }))
    return done
  })
}
