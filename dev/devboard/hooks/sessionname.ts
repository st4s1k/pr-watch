// The board names its session (the maintainer, 2026-10-07: "can the devboard upon start run /rename pr-watch-dev?";
// 2026-10-15: "I want the rename in devboard to call the session pr-watch-devboard", the board in its own session,
// the dev session keeping pr-watch-dev): a second after the session starts, it runs /rename pr-watch-devboard, so
// messages from other sessions find the board's session by name. A name another session on this Mac carries is
// skipped: a second session there becomes pr-watch-devboard-2, the next pr-watch-devboard-3. A session that already carries one of these names (a reload, a resume) or a
// name you gave it by hand keeps it. The names come from Claude Code's own records, ~/.claude/sessions/<pid>.json,
// each counted only while its process runs (a crashed session leaves its record behind).
import type { EngineInterface, On } from 'claude-code'
import { board } from './state.ts'

export const NAME = 'pr-watch-devboard'
const AFTER_MS = 1000                        // after the start, so the hook never holds the session up

// One record of ~/.claude/sessions: what this file reads of it
export type SessionRecord = { pid?: number; sessionId?: string; name?: string; nameSource?: string }

const isOurs = (name: string) => name === NAME || new RegExp('^' + NAME + '-\\d+$').test(name)

// The first of pr-watch-devboard, pr-watch-devboard-2, -3, … that no name in <taken> is
export function freeName(taken: readonly string[]) {
  for (let n = 1; ; n++) {
    const name = n === 1 ? NAME : NAME + '-' + n
    if (!taken.includes(name)) return name
  }
}

// The name to give this session, or '' when it keeps its own: one of ours, or one given by hand (/rename)
export function nameFor(own: SessionRecord | undefined, others: readonly SessionRecord[]) {
  if (own?.name && (isOurs(own.name) || own.nameSource === 'user')) return ''
  return freeName(others.map((r) => r.name || ''))
}

// Every session record on this Mac; one half-written or gone is skipped
async function records($: EngineInterface, dir: string) {
  const files = (await $.fs.list(dir)).filter((f) => f.kind === 'file' && f.name.endsWith('.json'))
  const all: SessionRecord[] = []
  for (const f of files) {
    try {
      all.push(JSON.parse(String(await $.fs.read(dir + '/' + f.name))))
    } catch (err) {
      // half-written or gone: skipped
    }
  }
  return all
}

// Of <pids>, the ones whose process runs now: ps lists only those
async function running($: EngineInterface, pids: number[]) {
  if (!pids.length) return new Set<number>()
  const { stdout } = await $.process.run(['/bin/ps', '-o', 'pid=', '-p', pids.join(',')])
  return new Set(stdout.split(/\s+/).filter(Boolean).map(Number))
}

async function nameSession($: EngineInterface) {
  try {
    const home = await $.env.get('HOME')
    const id = await $.session.id()
    const all = await records($, home + '/.claude/sessions')
    const others = all.filter((r) => r.sessionId !== id && Number(r.pid) > 0)
    const live = await running($, others.map((r) => Number(r.pid)))
    const name = nameFor(all.find((r) => r.sessionId === id), others.filter((r) => live.has(Number(r.pid))))
    if (name) await $.command.run({ command: 'rename', args: name })
  } catch (err) {
    $.ui.log('devboard: the session not named: ' + (err instanceof Error ? err.message : String(err)))
  }
}

// Its own session.start, matched to the sessions a person is at; only where the board runs (register.tsx sets it)
export function registerSessionName(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const out = await next(e)
    if (board.tools) $.clock.after(AFTER_MS, () => nameSession($))
    return out
  })
}
