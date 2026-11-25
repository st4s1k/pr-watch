// The session named after the chosen story by /rename. The program says the name (names.rs: the ticket number its title
// starts with, else its key, then the repo); this file only runs /rename and sets the title. A choice leaves the name in
// board.nameDue (register.tsx); this file's own timer runs /rename, because $.command.run refuses inside /ticketboard's
// command.run hook, and a timer started from that hook still counts as inside it. /rename waits for an idle session,
// so a typed /ticket-workflow KEY, or PR Watch's start prompt, is named by its own prompt's hook instead, before the skill's turn starts.
import type { EngineInterface, On } from 'claude-code'
import { board, wire } from './state.ts'
import { message } from './text.ts'
import { TICK_MS } from './timing.ts'

// What a prompt names the session, asked of the program (names.rs): the story's name for a typed /ticket-workflow KEY, or
// for the prompt PR Watch starts a session with; "" for any other prompt, outside a service repo, or when the program
// has no `name` word yet (an older one). `started` says it was the start prompt. The prompt's source is the program's to
// judge: only the person's own typed command counts (the maintainer, 2026-10-08: "your rename is still waiting for it's
// turn even though it should've been the first thing to do in the session")
export async function nameFor(prompt: string, source: string | null = 'user'): Promise<{ name: string; started: boolean }> {
  const none = { name: '', started: false }
  if (!board.service || !wire.call) return none
  try {
    return await wire.call('name', board.cwd, { names: board.data?.names ?? null, prompt, source })
  } catch {
    return none
  }
}

// The name the session is to have, from a pick or a start. A session that has it already is not renamed (a /clear or a
// reload loses board.named, and /rename would show as a line of its own); the module still remembers it as given.
export function wantName(name: string) {
  if (!name || name === board.named) return
  board.named = name
  if (!board.data || !board.data.me || board.data.me.name !== name) board.nameDue = name
}

// What /clear needs to name the session again before the board is read: the last name given in this folder
const titleKey = (cwd: string) => 'title:' + cwd
export async function remember($: EngineInterface, name: string) {
  await $.store.set(titleKey(board.cwd), name).catch(() => {})
}

// The name due is set now, and the call returns once /rename has run (it waits for an idle session). Everything the plugin
// says to the session waits for it (the maintainer, 2026-11-08: "the rename should always be the utmost first operation
// executed"). One /rename at a time; a second caller waits for the one under way.
let running: Promise<void> | null = null
// A /rename is due or under way; it waits for an idle session, so a hook inside a turn must not wait for it
export const renameWaits = () => Boolean(board.nameDue || running)
export function renameFirst($: EngineInterface): Promise<void> {
  const due = board.data?.names?.due                                                  // still named the old way: the name with the repo
  if (due && !board.nameDue && board.named !== due) board.nameDue = board.named = due
  const key = board.nameDue
  if (!key) return running || Promise.resolve()
  board.nameDue = ''
  const before = running || Promise.resolve()
  const mine = (async () => {
    await before
    await remember($, key)
    try {
      await $.command.run({ command: 'rename', args: key })
    } catch (err) {
      $.ui.toast('/rename ' + key + ' did not run (' + message(err) + ').')
    }
  })()
  running = mine
  void mine.then(() => { if (running === mine) running = null })
  return mine
}

export function registerRename(on: On) {
  // The prompt's own answer sets the name at once, as /rename would after the turn; the pick that follows names it no more
  on('classic.UserPromptSubmit', async ($, e, next) => {
    const r = await next(e)
    // A start from PR Watch is the first prompt, before the board has read anything: one read of the stories comes first
    // (about a second), then the program is asked again
    let found = await nameFor(e.prompt, e.source ?? null)
    if (found.started && !board.data) {
      await wire.read()
      found = await nameFor(e.prompt, e.source ?? null)
    }
    const name = found.name
    if (!name || name === board.named || r.sessionTitle) return r
    board.named = name
    if (board.nameDue === name) board.nameDue = ''
    await remember($, name)
    return { ...r, sessionTitle: name }
  })

  // A /clear gives a new session: the title goes in at its start, before any prompt, so no /rename line shows up. Only a
  // session with no title of its own, and only on a clear: a first start is no one's before, and a resume brings its own
  on('classic.SessionStart', async ($, e, next) => {
    const r = await next(e)
    if (e.source !== 'clear' || e.session_title || r.sessionTitle) return r
    const saved = await $.store.get(titleKey(e.cwd)).catch(() => null)
    if (typeof saved !== 'string' || !saved) return r
    board.named = saved
    return { ...r, sessionTitle: saved }
  })

  on('session.start', { isInteractive: true }, async ($, e, next) => {
    $.clock.every(TICK_MS, () => renameFirst($))
    return next(e)
  })
}
