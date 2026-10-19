// The groom session's world (runner/ts/groom.ts), read and written for real: the scope's wants file (state/.groom-wanted,
// the tools': .groom-wanted-tools) and lock (state/.groom.lock, .groom-tools.lock; its pid), state/.groomed (when the
// last groom began), runner/groom.py (state/groom.json) and a Claude session in the clone; its drops reach each queue
// through its runner's inbox. Its folders: world.mjs's folders().
import { appendFileSync, closeSync, openSync, renameSync, unlinkSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { sessionIn } from './sessionworld.mjs'
import { ageOf, alive, python, readText, sayer } from './world.mjs'

const LONGEST = 2 * 3600                            // seconds a groom lock may be held: a longer one is stale

// The GroomWorld of runner/ts/groom.ts, for <scope>: queues or tools
export function groomWorld(f, scope) {
  const tools = scope === 'tools'
  const wants = join(f.s, tools ? '.groom-wanted-tools' : '.groom-wanted')
  const lock = join(f.s, tools ? '.groom-tools.lock' : '.groom.lock')
  const groom = join(f.t, 'runner', 'groom.py')
  const lines = () => readText(wants).split('\n').filter(Boolean)
  const rid = (path) => {
    try {
      unlinkSync(path)
    } catch {}                                      // gone already
  }
  const make = (path) => {                          // a file made with this pid; false when it is there
    try {
      const fd = openSync(path, 'wx')
      writeFileSync(fd, String(process.pid))
      closeSync(fd)
      return true
    } catch {
      return false
    }
  }
  const held = () => {                              // the lock's holder runs: its pid is alive, and the lock is not
    const age = ageOf(lock)                         // older than a groom can take (a reboot may give the pid to
    if (age === null) return false                  // another process); no pid yet: a holder a moment old
    const pid = readText(lock).trim()
    return age < LONGEST && (/^\d+$/.test(pid) ? alive(pid) : age < 10)
  }
  return {
    t: f.t,
    repo: f.repo,
    scope,
    want: (added) => appendFileSync(wants, added.map((l) => `${l}\n`).join('')),
    wanted: lines,
    take: () => {                                   // one rename: an add after it starts a new file, none is lost
      const mine = `${wants}.${process.pid}`
      try {
        renameSync(wants, mine)
      } catch {
        return []
      }
      const taken = readText(mine).split('\n').filter(Boolean)
      rid(mine)
      return taken
    },
    lock: () => {
      if (make(lock)) return true
      const guard = `${lock}.takeover`
      if ((ageOf(guard) ?? 0) > 60) rid(guard)      // one left by a runner that died inside
      if (held() || !make(guard)) return false      // only one runner takes over a dead lock at a time
      try {
        return !held() && (rid(lock), make(lock))   // looked at again inside: the other may have just done it
      } finally {
        rid(guard)
      }
    },
    unlock: () => rid(lock),
    groomed: () => writeFileSync(join(f.s, '.groomed'), ''),
    begin: () => {
      python(groom, 'begin', scope)
    },
    summary: () => python(groom, 'summary', scope).out,
    session: sessionIn(f, f.repo),
    say: sayer(f),
  }
}
