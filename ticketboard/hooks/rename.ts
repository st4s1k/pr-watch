// The session named after the chosen story by /rename: the ticket number its title starts with (ABC-7:), else its key,
// then the repo (the maintainer, 2026-10-07: "renames the session with /rename to the parent ticket number", then "the
// ticket number like API-018 instead of API-... if possible? api as a fallback"). A choice leaves the name in
// board.nameDue (register.tsx); this file's own timer runs /rename, because $.command.run refuses inside /ticketboard's
// command.run hook, and a timer started from that hook still counts as inside it. /rename waits for an idle session,
// so a typed /ticket-workflow KEY is named by its own prompt's hook instead, before the skill's turn starts.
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

// The ticket number a story's title starts with (ABC-7:), else ''. Pure.
export const numberOf = (title: string) => /^([A-Z][A-Z0-9]*-\d+):/.exec(title)?.[1] || ''

// The names the board gave before the repo was added: each story's ticket number, else its key. Pure.
export function oldNames(data: Data): string[] {
  const listed = (data.stories || []).map((s) => numberOf(s.title) || s.key)
  return data.ok ? [data.story.code || data.story.key, ...listed] : listed
}

// The name a typed /ticket-workflow KEY gives the session (the maintainer, 2026-10-08: "your rename is still waiting for
// it's turn even though it should've been the first thing to do in the session"): the shown story's number for it or
// one of its subtasks, a listed story's number, else the key; '' for any other prompt, or outside a service repo. Pure.
const TYPED = /^\s*\/ticket-workflow\s+(?:start\s+)?([A-Za-z][A-Za-z0-9]*-\d+)\b/
export function typedName(prompt: string, data: Data | null): string {
  const key = TYPED.exec(prompt)?.[1]!.toUpperCase()
  if (!key || !data || !data.repo) return ''
  if (data.ok && (data.story.key === key || data.subtasks.some((s) => s.key === key))) return sessionName(data.story.code || data.story.key, data)
  const s = (data.stories || []).find((x) => x.key === key)
  return sessionName((s && numberOf(s.title)) || key, data)
}

export function registerRename(on: On) {
  // The prompt's own answer sets the name at once, as /rename would after the turn; the pick that follows names it no more
  on('classic.UserPromptSubmit', async ($, e, next) => {
    const r = await next(e)
    const name = board.away ? '' : typedName(e.prompt, board.data)     // away: the session keeps its own name
    if (!name || name === board.named || r.sessionTitle || (e.source && e.source !== 'user')) return r
    board.named = name
    if (board.nameDue === name) board.nameDue = ''
    return { ...r, sessionTitle: name }
  })


  on('session.start', { isInteractive: true }, async ($, e, next) => {
    $.clock.every(TICK_MS, async () => {
      const d = board.data
      if (d && d.me && d.repo && !board.away && !board.nameDue && oldNames(d).includes(d.me.name)) {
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
