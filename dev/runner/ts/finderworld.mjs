// The finder pass's world for real (runner/ts/finder.ts): the Refactor queue's items, the measures read from the clone
// (clippy's pedantic lints by name, the biggest .rs files under crates/), queue-add in the Refactor lane. Not tested for
// real (no test runs cargo); finder.test.mjs tests the pass on a made-up world.
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { bugWorld, gitOut, sayer } from './world.mjs'
import * as queuedir from './queuedir.mjs'
import { CARGO } from './cargoworld.mjs'

const CLIPPY_LIMIT = 600                            // seconds clippy has
const QUEUE_LIMIT = 120                             // seconds queue-add has
const TOP = 3                                       // the worst of each kind that a pass looks at

// The worst lints: clippy::pedantic's message codes counted, most first
function lints(repo) {
  const ran = spawnSync(CARGO, ['clippy', '--workspace', '--message-format=json', '--', '-W', 'clippy::pedantic'],
    { cwd: repo, encoding: 'utf8', timeout: CLIPPY_LIMIT * 1000, maxBuffer: 256 * 1024 * 1024 })
  const count = new Map()
  for (const line of splitLines(ran.stdout ?? '')) {
    let code = ''
    try {
      code = JSON.parse(line).message?.code?.code ?? ''
    } catch {
      continue                                      // a line that is not JSON is cargo's own
    }
    if (code.startsWith('clippy::')) count.set(code, (count.get(code) ?? 0) + 1)
  }
  return [...count].sort((a, b) => b[1] - a[1]).slice(0, TOP).map(([what, number]) => ({ kind: 'lint', what, number }))
}

// The biggest .rs files under crates/, by lines
function files(repo) {
  const sizes = splitLines(gitOut(repo, 'ls-files', 'crates/*.rs')).map((what) => {
    try {
      return { kind: 'file', what, number: splitLines(readFileSync(join(repo, what), 'utf8')).length }
    } catch {
      return { kind: 'file', what, number: 0 }     // gone since ls-files: no number, no item
    }
  })
  return sizes.sort((a, b) => b.number - a.number).slice(0, TOP)
}

export function finderWorld(f) {
  return {
    queued: () => queuedir.items('refactor').length,
    measures: () => [...lints(f.repo), ...files(f.repo)],
    add: (item) => bugWorld(f).add(item, 'refactor', QUEUE_LIMIT * 1000, true),
    now: () => new Date(),
    say: sayer(f),
  }
}
