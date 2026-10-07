// The session named after the chosen story by /rename: the ticket number its title starts with (ABC-7:), else its key,
// then the repo (the maintainer, 2026-10-07: "renames the session with /rename to the parent ticket number", then "the
// ticket number like API-018 instead of API-... if possible? api as a fallback"). A choice leaves the name in
// board.nameDue (register.tsx); this file's own timer runs /rename, because $.command.run refuses inside /ticketboard's
// command.run hook, and a timer started from that hook still counts as inside it.
import type { On } from 'claude-code'
import type { Data } from './model.ts'
import { board } from './state.ts'
import { message } from './text.ts'
import { TICK_MS } from './timing.ts'

// The session's name: the story's ticket number (else its key), then the repo, so two sessions on one story in two
// repos are told apart (the maintainer, 2026-10-07: "rename should include a repo suffix, to stop confusing sessions").
// A session still named the old way, the bare number of the story it shows, takes the new name by itself ("notify
// sessions with same names to apply the rename"): every session runs the board, so none needs a message.
export const sessionName = (id: string, data: Data | null) => id + (data && data.repo ? '-' + data.repo : '')

export function registerRename(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    $.clock.every(TICK_MS, async () => {
      const d = board.data
      if (d && d.ok && d.me && !board.nameDue) {
        const old = d.story.code || d.story.key
        const name = sessionName(old, d)
        if (d.me.name === old && name !== old && board.named !== name) board.nameDue = board.named = name   // still the old name
      }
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
