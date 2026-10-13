// Which cards are folded (folds.ts), kept in the board's own store ($.store) under FOLDS_KEY, for every session and
// past a reload: read here as a session starts where the board runs; written by input.ts after each click that folds
// or opens a card ($ never crosses an import)
import type { On } from 'claude-code'
import { foldsOf } from './folds.ts'
import { board, view } from './state.ts'

export const FOLDS_KEY = 'folds'

export function registerFolds(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const out = await next(e)
    if (!board.tools) return out                 // only where the board runs (register.tsx sets it)
    try {
      view.folds = foldsOf(await $.store.get(FOLDS_KEY))
      $.ui.invalidate('ui.render')               // an open pane draws them now
    } catch (err) {
      // none kept yet
    }
    return out
  })
}
