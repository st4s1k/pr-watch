// The groom session's world (runner/ts/groom.ts), read and written for real: state/.groomed (when the last one
// began), runner/groom.py (state/groom.json), a Claude session in ../pr-watch, and the tools' work.md committed in the
// tools' git. Its folders come from run-queue.sh, as ts passes them (runner/ts.sh).
import { spawnSync } from 'node:child_process'
import { statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { sessionIn } from './sessionworld.mjs'
import { intoLog, python, sayer } from './world.mjs'

const COMMIT = 'work.md: the weekly groom dropped what shipped or was there twice'

// The GroomWorld of runner/ts/groom.ts
export function groomWorld(f) {
  const groomed = join(f.s, '.groomed')
  const groom = join(f.t, 'runner', 'groom.py')
  const git = (args, stdio) => spawnSync('git', ['-C', f.t, ...args], { stdio })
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
    commitWork: () => {                             // a git that fails says why in queue.log, as from bash
      if (git(['diff', '--quiet', 'HEAD', '--', 'work.md'], 'ignore').status === 0) return
      intoLog(f.log, (fd) => git(['commit', '-q', '-m', COMMIT, '--', 'work.md'], ['ignore', 'inherit', fd]))
    },
    say: sayer(f),
  }
}
