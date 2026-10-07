// The session named after the chosen story by /rename (the maintainer, 2026-10-07: "choosing a ticket in the board
// automatically renames the session with /rename to the parent ticket number"). A choice leaves the key in
// board.nameDue (register.tsx); this file's own timer runs /rename, because $.command.run refuses inside /ticketboard's
// command.run hook, and a timer started from that hook still counts as inside it.
import type { On } from 'claude-code'
import { board } from './state.ts'
import { message } from './text.ts'
import { TICK_MS } from './timing.ts'

export function registerRename(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    $.clock.every(TICK_MS, async () => {
      const key = board.nameDue
      if (!key) return
      board.nameDue = ''
      try {
        await $.command.run({ command: 'rename', args: key })
      } catch (err) {
        $.ui.toast('/rename ' + key + ' did not run (' + message(err) + ').')
      }
    })
    return next(e)
  })
}
