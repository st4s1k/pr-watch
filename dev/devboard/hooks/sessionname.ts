// The board names its session pr-watch-dev, so messages from other sessions find the board's session by name (the
// maintainer, 2026-10-07: "can the devboard upon start run /rename pr-watch-dev?"). The board ran in a Ghostty split
// of its own as pr-watch-devboard for a night, then came back to the dev session (2026-10-15: "gotta move back to
// naming the session for the devboard pr-watch-dev, as it was before, in project dir and so on, the split doesn't work
// as well as I hoped"). /devboard names it, never the start: the hooks load in every session in the clone, and each
// took the name ("why is devboard running automatically in this repo?"). A session that already carries the name (a
// reload, a resume) or a name given by hand keeps it. When another live session has the name, there is no
// pr-watch-dev-2 ("I want a message saying that a devboard is already running, want to stop that session and restart
// here?"): the pane asks in place of the board (components/TakeOver.tsx). Yes stops that session (kill: only one still
// named pr-watch-dev) and takes the name; No closes the pane. The names come from Claude Code's own records,
// ~/.claude/sessions/<pid>.json, each counted only while its process runs (a crashed session leaves its record behind).
import type { EngineInterface, On } from 'claude-code'
import { forgetLaid } from './laid.ts'
import { PANE } from './state.ts'

export const NAME = 'pr-watch-dev'
const RENAME_MS = 0                          // on the next tick: never a command inside the /devboard command

// One record of ~/.claude/sessions: what this file reads of it
export type SessionRecord = { pid?: number; sessionId?: string; name?: string; nameSource?: string; cwd?: string }

// The question the pane asks: the session that holds the name, and the home folder, for ~ in its folder
export const asking = { held: null as SessionRecord | null, home: '' }

// The board's names before: pr-watch-dev-2 for a second board, pr-watch-devboard(-2) for the split's
const isOurs = (name: string) => /^pr-watch-dev(board)?(-\d+)?$/.test(name)

// Whether /devboard gives this session the name: not when it has it, nor when it carries a name given by hand
export const takesName = (own: SessionRecord | undefined) =>
  !own?.name || (own.name !== NAME && (isOurs(own.name) || own.nameSource !== 'user'))

// The other live session that has the name, if one does
export const holderOf = (live: readonly SessionRecord[]) => live.find((r) => r.name === NAME)

// Whether the status line shows with the board closed: only in the board's session, never in the clone's other
// sessions (the maintainer, 2026-10-15: "so about that devboard info in a terminal without a devboard, what's up with
// that?")
export const showsStatus = (name: string | undefined) => name === NAME

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// One session record; null when half-written or gone
async function recordAt($: EngineInterface, path: string): Promise<SessionRecord | null> {
  try {
    return JSON.parse(String(await $.fs.read(path)))
  } catch (err) {
    return null
  }
}

async function jsonFiles($: EngineInterface, dir: string) {
  return (await $.fs.list(dir)).filter((f) => f.kind === 'file' && f.name.endsWith('.json')).map((f) => dir + '/' + f.name)
}

// Every session record on this Mac; one half-written or gone is skipped
async function records($: EngineInterface, dir: string) {
  const all: SessionRecord[] = []
  for (const path of await jsonFiles($, dir)) {
    const r = await recordAt($, path)
    if (r) all.push(r)
  }
  return all
}

// This session's name now, from its record; '' when it has none. The record's file is kept from the first look and
// looked for again once it no longer holds this session (/clear gives the session a new id)
let ownFile = ''
export async function ownName($: EngineInterface) {
  const id = await $.session.id()
  let own = ownFile ? await recordAt($, ownFile) : null
  if (own?.sessionId !== id) {
    own = null
    ownFile = ''
    for (const path of await jsonFiles($, ((await $.env.get('HOME')) || '') + '/.claude/sessions')) {
      const r = await recordAt($, path)
      if (r?.sessionId === id) {
        own = r
        ownFile = path
        break
      }
    }
  }
  return own?.name || ''
}

// Of <pids>, the ones whose process runs now: ps lists only those
async function running($: EngineInterface, pids: number[]) {
  if (!pids.length) return new Set<number>()
  const { stdout } = await $.process.run(['/bin/ps', '-o', 'pid=', '-p', pids.join(',')])
  return new Set(stdout.split(/\s+/).filter(Boolean).map(Number))
}

// This session's record, the other sessions whose process runs, and the home folder
async function sessions($: EngineInterface) {
  const home = (await $.env.get('HOME')) || ''
  const id = await $.session.id()
  const all = await records($, home + '/.claude/sessions')
  const others = all.filter((r) => r.sessionId !== id && Number(r.pid) > 0)
  const live = await running($, others.map((r) => Number(r.pid)))
  return { own: all.find((r) => r.sessionId === id), live: others.filter((r) => live.has(Number(r.pid))), home }
}

function renameSoon($: EngineInterface) {
  $.clock.after(RENAME_MS, () => $.command.run({ command: 'rename', args: NAME })
    .catch((err) => $.ui.log('devboard: the session not named: ' + message(err))))
}

// /devboard, before the pane opens: the session takes the name, or the pane asks first. A failed read names nothing
// and the board opens
export async function claimName($: EngineInterface) {
  asking.held = null
  try {
    const s = await sessions($)
    if (!takesName(s.own)) return
    asking.held = holderOf(s.live) || null
    asking.home = s.home
    if (!asking.held) renameSoon($)
  } catch (err) {
    $.ui.log('devboard: the session not named: ' + message(err))
  }
}

function asked($: EngineInterface, held: SessionRecord | null) {
  asking.held = held
  forgetLaid()
  $.ui.invalidate('ui.render')
}

// Yes: read again, stop the session only while it still has the name, then take it. Another session that took the
// name meanwhile is asked about in its place; a stop that fails keeps the question and says why
export async function takeOver($: EngineInterface) {
  const held = asking.held
  if (!held) return
  try {
    const now = holderOf((await sessions($)).live)
    if (now && now.pid !== held.pid) return asked($, now)
    if (now) {
      const r = await $.process.run(['/bin/kill', String(now.pid)], { timeoutMs: 10000 })
      if (r.exitCode !== 0) throw new Error(r.stderr.trim() || 'exit ' + r.exitCode)
    }
  } catch (err) {
    $.ui.toast('Could not stop that session: ' + message(err))
    return
  }
  asked($, null)
  renameSoon($)
}

// No: nothing runs here
export function keepThere($: EngineInterface) {
  asked($, null)
  return $.ui.close({ id: PANE })
}

// The pane closed by its ✕: the question goes with it
export function registerSessionName(on: On) {
  on('ui.close', { id: PANE }, async ($, e, next) => {
    asking.held = null
    return next(e)
  })
}
