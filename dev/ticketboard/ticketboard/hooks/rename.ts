// The session named after the chosen story by /rename: the ticket number its title starts with (ABC-7:), else its key,
// then the repo (the maintainer, 2026-10-07: "renames the session with /rename to the parent ticket number", then "the
// ticket number like BIL-018 instead of ABC-... if possible? ABC as a fallback"). A choice leaves the name in
// board.nameDue (register.tsx); this file's own timer runs /rename, because $.command.run refuses inside /ticketboard's
// command.run hook, and a timer started from that hook still counts as inside it. /rename waits for an idle session,
// so a typed /ticket-workflow KEY, or PR Watch's start prompt, is named by its own prompt's hook instead, before the skill's turn starts.
import type { EngineInterface, On } from 'claude-code'
import type { Data } from './model.ts'
import { board, wire } from './state.ts'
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
// The prompt PR Watch starts a session with (crates/features/tickets/src/mysession.rs): "Use the <skill> skill: let's work on KEY"
const STARTED = /^\s*Use the \S+ skill: let's work on ([A-Za-z][A-Za-z0-9]*-\d+)\b/
export const startKey = (prompt: string) => STARTED.exec(prompt)?.[1] || ''
export function typedName(prompt: string, data: Data | null): string {
  const key = (TYPED.exec(prompt)?.[1] || startKey(prompt)).toUpperCase()
  if (!key || !data || !data.repo) return ''
  if (data.ok && (data.story.key === key || data.subtasks.some((s) => s.key === key))) return sessionName(data.story.code || data.story.key, data)
  const s = (data.stories || []).find((x) => x.key === key)
  return sessionName((s && numberOf(s.title)) || key, data)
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
  const d = board.data
  if (d && d.me && d.repo && !board.nameDue && oldNames(d).includes(d.me.name)) {
    const name = sessionName(d.me.name, d)
    if (board.named !== name) board.nameDue = board.named = name                     // still the old name
  }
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
    // (about a second). Its own form is exact, so the prompt's source is not asked (a command-line prompt has its own)
    const started = Boolean(startKey(e.prompt))
    if (started && !board.data) await wire.read()
    const name = typedName(e.prompt, board.data)
    if (!name || name === board.named || r.sessionTitle || (!started && e.source && e.source !== 'user')) return r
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
