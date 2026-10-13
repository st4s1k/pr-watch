// The groom session's world (runner/ts/groom.ts), read and written for real: state/.groomed (when the last one
// began), runner/groom.py (state/groom.json) and a Claude session in the clone; its drops reach each queue through its
// runner's inbox. Its folders: world.mjs's folders().
import { statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { sessionIn } from './sessionworld.mjs'
import { python, sayer } from './world.mjs'

// The GroomWorld of runner/ts/groom.ts
export function groomWorld(f) {
  const groomed = join(f.s, '.groomed')
  const groom = join(f.t, 'runner', 'groom.py')
  return {
    t: f.t,
    repo: f.repo,
    lane: f.lane,
    groomedAgo: () => {
      try {
        return (Date.now() - statSync(groomed).mtimeMs) / 1000
      } catch {
        return null
      }
    },
    groomed: () => writeFileSync(groomed, ''),
    begin: () => {
      python(groom, 'begin')
    },
    summary: () => python(groom, 'summary').out,
    session: sessionIn(f, f.repo),
    say: sayer(f),
  }
}
