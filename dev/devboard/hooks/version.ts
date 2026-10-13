// The board's own version (the maintainer, 2026-10-07: the board is loaded from its folder, and Claude Code reloads it
// by itself when its files change): once it loads onto a version newer than the last one it ran, one toast, "devboard
// updated to 1.6.0", and the Dev tools fold's line says it until the read after the next. The last version run is
// kept in $.store ("lastVersion"), so a second session, or a reload onto the same version, says nothing; the very
// first run only notes it.
import type { EngineInterface, On } from 'claude-code'
import { board } from './state.ts'

const KEY = 'lastVersion'
const SHOWN_READS = 2                       // the fold says it until this many reads have ended since the load

const parts = (v: string) => v.split('.').map((p) => Number.parseInt(p, 10) || 0)

// <a> newer than <b>, as x.y.z numbers ("1.10.0" after "1.9.3"); <b> no version: false
export function newer(a: string, b: unknown) {
  if (typeof b !== 'string' || !b) return false
  const x = parts(a)
  const y = parts(b)
  for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0)
  return false
}

// A read ended: the note lives on until SHOWN_READS reads have ended since the load
export const afterVersionRead = (u: typeof board.updated) => (!u || u.reads + 1 >= SHOWN_READS ? null : { ...u, reads: u.reads + 1 })

// The version on disk now: what the board loaded (plugin.json beside its hooks)
async function version($: EngineInterface) {
  for (const path of [$.plugin.root + '/.claude-plugin/plugin.json', $.plugin.root + '/plugin.json']) {
    try {
      const found = JSON.parse(String(await $.fs.read(path))).version
      if (typeof found === 'string' && found) return found
    } catch (err) {
      // not there: the other place
    }
  }
  return ''
}

async function loaded($: EngineInterface) {
  const now = await version($)
  if (!now) return
  try {
    const last = await $.store.get(KEY)
    if (last === now) return
    await $.store.set(KEY, now)
    if (!newer(now, last)) return            // the first run, or an older version put back: nothing to say
    board.updated = { version: now, reads: 0 }
    $.ui.toast('devboard updated to ' + now)
  } catch (err) {
    // no store: nothing to compare with
  }
}

// Its own session.start, matched to the sessions a person is at (register.tsx's takes every session)
export function registerVersion(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const out = await next(e)
    if (board.tools) await loaded($)         // only where the board runs (register.tsx sets it)
    return out
  })
}
