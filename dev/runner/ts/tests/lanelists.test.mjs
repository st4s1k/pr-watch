// The lanes table (devboard/hooks/reader/lanetable.ts) is the one place that names the lanes: no runner or board code
// holds a list of lane names, or a map from one lane name to another. Walks the .ts, .tsx and .mjs files under runner/
// and devboard/hooks/ (not tests/ and node_modules), comment lines left out. Run:
//   node --no-warnings --test runner/ts/tests/lanelists.test.mjs
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { RUNNERS } from '../../../devboard/hooks/reader/lanetable.ts'
import { folders } from '../world.mjs'
import { RUNNERS as CONTROLLED } from '../control.ts'

const DEV = fileURLToPath(new URL('../../../', import.meta.url))
const NAME = '(?:app|queue|runner|bugs|testfix|tests|tools|suite|refactor)'   // a lane's name
const Q = `'(${NAME}?)'`                                                  // a quoted name, or '' (the feature runner's env name)
const LIST = new RegExp(`\\[\\s*${Q}\\s*,\\s*${Q}`)                          // ['bugs', 'testfix']
const MAP = new RegExp(`\\b\\w+\\s*:\\s*${Q}\\s*,\\s*\\w+\\s*:\\s*${Q}`)       // app: 'queue', bugs: 'bugs'

// The lines that may hold such a list, and why (path, a part of the line)
const ALLOWED = [
  ['devboard/hooks/reader/lanetable.ts', '', 'the table itself'],
  ['runner/ts/stop.ts', 'BUILDS', 'work folders, not lanes'],
  ['runner/ts/shipdocs.ts', 'QUIET', 'work folders, not lanes'],
  ['runner/ts/sonar.ts', "['bugs', 'tools']", 'the two lanes Sonar queues to'],
]

const code = (line) => line.replace(/\s\/\/ .*$/, '')
const comment = (line) => /^(\/\/|#|\*)/.test(line.trim())
const named = (m) => !!m && (m[1] !== '' || m[2] !== '')          // two empty strings are no lane
const holds = (line) => named(LIST.exec(code(line))) || named(MAP.exec(code(line)))

function files(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    if (e.name === 'tests' || e.name === 'node_modules') return []
    const path = join(dir, e.name)
    if (e.isDirectory()) return files(path)
    return /\.(ts|tsx|mjs)$/.test(e.name) ? [path] : []
  })
}

test('no runner or board code holds a list of lane names outside lanetable.ts', () => {
  const found = []
  for (const path of [...files(join(DEV, 'runner')), ...files(join(DEV, 'devboard/hooks'))]) {
    const name = relative(DEV, path)
    readFileSync(path, 'utf8').split('\n').forEach((line, n) => {
      if (comment(line) || !holds(line)) return
      if (ALLOWED.some(([file, part]) => file === name && line.includes(part))) return
      found.push(`${name}:${n + 1}: ${line.trim()}`)
    })
  }
  assert.deepEqual(found, [])
})

test('the guard catches a list or a map of lane names', () => {
  for (const line of ["const A = ['bugs', 'testfix']", "const B = { app: 'queue', bugs: 'bugs' }", "x = ['', 'bugs', 'tools']"]) {
    assert.ok(holds(line), line)
  }
  assert.ok(!holds("const lane = 'bugs'"))
})

test('refactor is a runner everywhere: the table, the control, the folders', () => {
  assert.ok(RUNNERS.some((r) => r.id === 'refactor' && r.tmux === 'pr-watch-refactor' && r.tag === '[refactor] '))
  assert.ok(CONTROLLED.some((r) => r.name === 'pr-watch-refactor' && r.id === 'refactor'))
  const f = folders({ LANE: 'refactor', HOME: '/h', PR_WATCH_WORK: '/w' })
  assert.deepEqual([f.dev, f.fix, f.tag, f.pauses], ['/w/refactor', '/w/refactor-fix', '[refactor] ', 'refactor'])
  assert.equal(f.stop, 'refactor')                     // its stop is its lane id (holds.ts)
})
