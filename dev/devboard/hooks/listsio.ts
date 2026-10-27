// The board's dropdown picks, kept in $.state so a reload of the board keeps them: how many items each list card shows
// (lists.ts), the Usage card's chart, the week or the day (dayview.ts), and the day open (a day's first hour in ms).
// Read as the session starts, written after each pick (its option's press, register.tsx, then this hook; a click on the
// week chart's day, input.ts, calls keepPicks)
import { atom, read, update } from 'claude-code'
import type { EngineInterface, On } from 'claude-code'
import { chartOf } from './dayview.ts'
import { picksOf } from './lists.ts'
import { board, PANE, view } from './state.ts'

const kept = atom({ plugin: 'devboard', key: 'rows' } as const, {} as Record<string, string>)
const keptChart = atom({ plugin: 'devboard', key: 'chart' } as const, 'week' as string)
const keptDay = atom({ plugin: 'devboard', key: 'day' } as const, null as number | null)

// The chart and the day open, kept for the next sessions
export async function keepPicks($: EngineInterface) {
  await update($, keptChart, () => view.chart)
  await update($, keptDay, () => view.day)
}

export function registerLists(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const out = await next(e)
    if (board.tools) {                                   // only where the board runs (register.tsx sets it)
      view.picks = picksOf(await read($, kept))
      view.chart = chartOf(await read($, keptChart))
      const day = await read($, keptDay)
      view.day = typeof day === 'number' ? day : null
    }
    return out
  })
  on('ui.press', { element: /^rows-\w+:/ }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await update($, kept, () => ({ ...view.picks }))
    return done
  })
  on('ui.press', { element: /^u-(chart:|day-)/ }, async ($, e, next) => {   // the dropdown's options, the Day view's ‹ › and back
    const done = await next(e)
    if (e.requestId === PANE) await keepPicks($)
    return done
  })
}
