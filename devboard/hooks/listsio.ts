// The board's dropdown picks, kept in $.state so a reload of the board keeps them: how many items each queue card shows
// (lists.ts) and the Usage card's chart, the week or the day (dayview.ts). Read as the session starts, written after
// each pick (its option's press, register.tsx, then this hook)
import { atom, read, update } from 'claude-code'
import type { On } from 'claude-code'
import { chartOf } from './dayview.ts'
import { picksOf } from './lists.ts'
import { board, PANE, view } from './state.ts'

const kept = atom({ plugin: 'devboard', key: 'rows' } as const, {} as Record<string, string>)
const keptChart = atom({ plugin: 'devboard', key: 'chart' } as const, 'week' as string)

export function registerLists(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const out = await next(e)
    if (board.tools) {                                   // only where the board runs (register.tsx sets it)
      view.picks = picksOf(await read($, kept))
      view.chart = chartOf(await read($, keptChart))
    }
    return out
  })
  on('ui.press', { element: /^rows-\w+:/ }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await update($, kept, () => ({ ...view.picks }))
    return done
  })
  on('ui.press', { element: /^u-chart:/ }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await update($, keptChart, () => view.chart)
    return done
  })
}
