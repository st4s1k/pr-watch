// The session named after the chosen story by /rename: the ticket number its title starts with (ABC-7:), else its key (the maintainer,
// 2026-10-07: "renames the session with /rename to the parent ticket number", then "the ticket number like API-018
// instead of API-... if possible? api as a fallback"). A choice leaves the key in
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
