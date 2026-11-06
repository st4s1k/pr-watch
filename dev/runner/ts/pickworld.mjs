// The PickWorld of runner/ts/testpick.ts, read for real in the tests job's checkout (../pr-watch-work/test): git's
// changed files and `cargo metadata`'s workspace packages.
import { spawnSync } from 'node:child_process'
import { relative } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { CARGO } from './cargoworld.mjs'
import { rustRoot } from './rustroot.mjs'
import { git } from './world.mjs'

// <test>: the checkout
export function pickWorld(test) {
  return {
    changedSince: (from, sha) => {
      const ran = git(test, 'diff', '--name-only', `${from}..${sha}`)
      return ran.status === 0 ? splitLines(ran.stdout ?? '') : null
    },
    packages: () => {                               // it failing: null, so the whole workspace runs
      const root = rustRoot(test)
      const ran = spawnSync(CARGO, ['metadata', '--format-version', '1', '--no-deps'],
        { cwd: root, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
      if (ran.status !== 0) return null
      try {
        return JSON.parse(ran.stdout).packages.map((p) => ({
          name: p.name,
          dir: relative(root, p.manifest_path.replace(/\/Cargo\.toml$/, '')),
          lib: p.targets.some((t) => t.kind.includes('lib')),
          deps: p.dependencies.map((d) => d.name),
        }))
      } catch { return null }
    },
  }
}
