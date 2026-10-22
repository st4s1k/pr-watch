// Runs the pictures' Swift tools (readwords.swift, blurboxes.swift): each is built once into
// ~/.cache/pr-watch-pictures/, named by its source's hash, and run from there (swift reading the script builds it again
// each run: 17 s, not 10).
// SWIFT_TOOLS names a folder with them as programs instead: the tests' fakes.
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { accessSync, constants, mkdirSync, readFileSync, renameSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { Failed } from './realwords.ts'

const HERE = dirname(fileURLToPath(import.meta.url))
const CACHE = join(homedir(), '.cache', 'pr-watch-pictures')

const last = (text, n) => [...text.trim()].slice(-n).join('')   // Python's [-n:], in code points

const runnable = (path) => {
  try {
    accessSync(path, constants.X_OK)
    return true
  } catch {
    return false
  }
}

// The tool's program: the fake one, else the built one, built now when its source changed (<here>: where the
// sources are, <cache>: where the built ones go; the tests give their own)
export function program(name, here = HERE, cache = CACHE) {
  if (process.env.SWIFT_TOOLS) return join(process.env.SWIFT_TOOLS, name)
  const source = join(here, `${name}.swift`)
  const built = join(cache, `${name}-${createHash('sha1').update(readFileSync(source)).digest('hex').slice(0, 12)}`)
  if (!runnable(built)) {
    mkdirSync(cache, { recursive: true })
    const part = `${built}.${process.pid}`           // two builds at once each write their own, then one wins
    const made = spawnSync('swiftc', ['-O', source, '-o', part], { encoding: 'utf8' })
    if (made.status !== 0) throw new Failed(`${name}.swift does not build: ${last(made.stderr ?? String(made.error), 800)}`)
    renameSync(part, built)
  }
  return built
}

// The tool's output; <given> goes to its input
export function run(name, args, given = '', here = HERE, cache = CACHE) {
  const done = spawnSync(program(name, here, cache), args, { input: given, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
  if (done.status !== 0) throw new Failed(`${name}: ${last(done.stderr || done.stdout || String(done.error ?? ''), 800)}`)
  return done.stdout
}
