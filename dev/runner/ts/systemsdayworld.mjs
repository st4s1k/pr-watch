// The daily run's world for real (runner/ts/systemsday.ts): origin/main's head, fetched first; state/.systems-day, the head
// the last daily run looked at; the files changed since it; the run on the private github.com copy (systemsworld.mjs),
// pushed from the clone, which has the commit; queue-add with --force in the Bugs lane for a fix item. Its folders:
// world.mjs's folders(). The push and the run are not tested for real (no test pushes or runs gh).
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { runSystems } from './systemsworld.mjs'
import { bugWorld, git, gitOut, quietGit, readText, sayer } from './world.mjs'

const QUEUE_LIMIT = 120                             // seconds queue-add has

export function systemsDayWorld(f) {
  const seenFile = join(f.s, '.systems-day')
  const seen = () => readText(seenFile).trim()
  return {
    head: () => {                                   // '' when there is no origin/main to read
      quietGit(f.repo, 'fetch', '-q', 'origin')
      return gitOut(f.repo, 'rev-parse', '--verify', '-q', 'origin/main')
    },
    seen,
    see: (sha) => writeFileSync(seenFile, sha + '\n'),
    now: () => new Date(),
    // the files changed since the last daily run; none kept, or the kept one gone from git: every Rust file at <sha>
    changed: (sha) => {
      const since = seen()
      const diff = /^[0-9a-f]{7,64}$/.test(since) ? git(f.repo, 'diff', '--name-only', since, sha) : null
      return splitLines(diff?.status === 0 ? diff.stdout.trim() : gitOut(f.repo, 'ls-tree', '-r', '--name-only', sha, '--', 'crates', 'Cargo.toml', 'Cargo.lock'))
    },
    systems: (sha, log, said) => runSystems(f.repo, sha, log, said),
    systemsLog: (sha) => join(f.t, 'sessions', `systems-${sha.slice(0, 7)}.log`),
    add: (item, lane) => bugWorld(f).add(item, lane, QUEUE_LIMIT * 1000, true),
    say: sayer(f),
  }
}
