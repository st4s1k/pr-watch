// The holds have one writer and one reader (devboard/hooks/reader/holds.ts, runner/ts/control.ts): no other runner or
// board code names a hold file (PAUSED, STOP, STOPPED, PAUSE-AT, .off-); the old names live in holds.ts (to read),
// control.ts (to take away) and holdmove.mjs (to move). Walks the .ts, .tsx and .mjs files under runner/ and
// devboard/hooks/ (not tests/ and node_modules), comment lines left out. Run:
//   node --no-warnings --test runner/ts/tests/holdfiles.test.mjs
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const DEV = fileURLToPath(new URL('../../../', import.meta.url))
const OLD = /['"`](?:PAUSED|STOP)(?:-[^'"`]*)?['"`]|PAUSED-\$|STOP-\$|PAUSE-AT|\.off-/
const STOPPED = /['"`]STOPPED['"`]/
const OWNERS = ['devboard/hooks/reader/holds.ts', 'runner/ts/control.ts', 'runner/ts/holdmove.mjs', 'runner/ts/laneids.mjs', 'runner/ts/lanerefactor.mjs']   // they may name the old files (laneids.mjs gives them the ids first)
const code = (line) => line.replace(/\s\/\/ .*$/, '')
const comment = (line) => /^(\/\/|#|\*)/.test(line.trim())

function files(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    if (e.name === 'tests' || e.name === 'node_modules') return []
    const path = join(dir, e.name)
    if (e.isDirectory()) return files(path)
    return /\.(ts|tsx|mjs)$/.test(e.name) ? [path] : []
  })
}

const found = (rule, except) => {
  const lines = []
  for (const path of [...files(join(DEV, 'runner')), ...files(join(DEV, 'devboard/hooks'))]) {
    const name = relative(DEV, path)
    if (except.includes(name)) continue
    readFileSync(path, 'utf8').split('\n').forEach((line, n) => {
      if (!comment(line) && rule.test(code(line))) lines.push(`${name}:${n + 1}: ${line.trim()}`)
    })
  }
  return lines
}

test('no code but holds.ts, control.ts, holdmove.mjs, laneids.mjs and lanerefactor.mjs names an old hold file', () => {
  assert.deepEqual(found(OLD, OWNERS), [])
})

test('the name STOPPED is spelled in holds.ts alone; the others import it', () => {
  assert.deepEqual(found(STOPPED, ['devboard/hooks/reader/holds.ts']), [])
})

test('the guard catches a hold file named in code', () => {
  for (const line of ["w.there('PAUSED')", "w.remove(`.off-${name}`)", "const a = 'STOP-bugs'", 'f.at(`PAUSE-AT-${lane}`)', "x('STOPPED')"]) {
    assert.ok(OLD.test(line) || STOPPED.test(line), line)
  }
  assert.ok(!OLD.test("const paused = holds.paused") && !STOPPED.test('stopped: STOPPED'))
})
