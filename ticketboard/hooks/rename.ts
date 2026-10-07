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
// A session still named the old way, the bare number of a story of this repo, whichever the board shows, takes the
// repo too, by itself ("notify sessions with same names to apply the rename"): every session runs the board, so none
// needs a message.
export const sessionName = (id: string, data: Data | null) => id + (data && data.repo ? '-' + data.repo : '')

// The names the board gave before the repo was added: each story's ticket number, else its key. Pure.
export function oldNames(data: Data): string[] {
  const listed = (data.stories || []).map((s) => /^([A-Z][A-Z0-9]*-\d+):/.exec(s.title)?.[1] || s.key)
  return data.ok ? [data.story.code || data.story.key, ...listed] : listed
}

export function registerRename(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    $.clock.every(TICK_MS, async () => {
      const d = board.data
      if (d && d.me && d.repo && !board.nameDue && oldNames(d).includes(d.me.name)) {
        const name = sessionName(d.me.name, d)
        if (board.named !== name) board.nameDue = board.named = name                     // still the old name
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
