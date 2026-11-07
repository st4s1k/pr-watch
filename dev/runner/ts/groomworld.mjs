// The groom session's world (runner/ts/groom.ts), read and written for real: the scope's wants file (state/.groom-wanted,
// the tools': .groom-wanted-tools) and lock (state/.groom.lock, .groom-tools.lock; its pid), state/.groomed (when the
// last groom began), the tool groom (state/groom.json) and a Claude session in the clone; its drops reach each queue
// through its runner's inbox. Its folders: world.mjs's folders().
import { appendFileSync, closeSync, openSync, renameSync, unlinkSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { spawnSync } from 'node:child_process'
import { programOf } from './boardread.mjs'
import { tellSession } from './flowworld.mjs'
import { DEV } from './flow.ts'
import { sessionIn } from './sessionworld.mjs'
import { ageOf, alive, readText, sayer, tool } from './world.mjs'

const LONGEST = 2 * 3600                            // seconds a groom lock may be held: a longer one is stale

// The GroomWorld of runner/ts/groom.ts, for <scope>: queues or tools
export function groomWorld(f, scope) {
  const tools = scope === 'tools'
  const wants = join(f.s, tools ? '.groom-wanted-tools' : '.groom-wanted')
  const locks = [scope !== 'tools' && '.groom.lock', scope !== 'queues' && '.groom-tools.lock'].filter(Boolean).map((n) => join(f.s, n))
                                                    // all (the sweep) takes both, so no add's groom runs beside it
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
  const held = (lock) => {                          // the lock's holder runs: its pid is alive, and the lock is not
    const age = ageOf(lock)                         // older than a groom can take (a reboot may give the pid to
    if (age === null) return false                  // another process); no pid yet: a holder a moment old
    const pid = readText(lock).trim()
    return age < LONGEST && (/^\d+$/.test(pid) ? alive(pid) : age < 10)
  }
  const take = (lock) => {                          // one lock taken; a dead holder's taken over
    if (make(lock)) return true
    const guard = `${lock}.takeover`
    if ((ageOf(guard) ?? 0) > 60) rid(guard)        // one left by a runner that died inside
    if (held(lock) || !make(guard)) return false    // only one runner takes over a dead lock at a time
    try {
      return !held(lock) && (rid(lock), make(lock)) // looked at again inside: the other may have just done it
    } finally {
      rid(guard)
    }
  }
  // prw-dev run groom-check <args> (the Rust program last built); not built or failed: no answer, the model runs as before
  const check = (...args) => spawnSync(programOf(f.t), ['run', 'groom-check', ...args],
    { encoding: 'utf8', env: { ...process.env, PR_WATCH_TOOLS: f.t, PR_WATCH_REPO: f.repo } })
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
    lock: () => {                                   // every lock of the scope, or none
      const got = []
      for (const l of locks) {
        if (!take(l)) {
          got.forEach(rid)
          return false
        }
        got.push(l)
      }
      return true
    },
    unlock: () => locks.forEach(rid),
    groomed: () => writeFileSync(join(f.s, '.groomed'), ''),
    begin: () => {
      tool('groom', 'begin', scope)
    },
    summary: () => tool('groom', 'summary', scope).out,
    tell: (line) => tellSession(DEV, line, f.s),
    clean: (titles) => {
      const ran = check('add', ...titles)
      return ran.status === 0 && ran.stdout.trim() === 'clean'
    },
    sweepTask: () => {
      const ran = check('sweep')
      try {
        return ran.status === 0 ? JSON.parse(ran.stdout) : null
      } catch {
        return null                                 // nothing due prints nothing
      }
    },
    session: sessionIn(f, f.repo),
    say: sayer(f),
  }
}
