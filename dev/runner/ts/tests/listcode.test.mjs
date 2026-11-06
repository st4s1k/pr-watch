// The list era is over: no runner or board code opens WORK.md, dev/work.md or dev/tests-work.md as a queue (the queue is
// the folders under dev/queue/). Walks the .ts, .mjs and .sh files under runner/ and devboard/hooks/ (not tests/ and
// node_modules), comment lines left out; nor an inbox remove-*.txt file (a removal is queuedir drop). Run:
//   node --no-warnings --test runner/ts/tests/listcode.test.mjs
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const DEV = fileURLToPath(new URL('../../../', import.meta.url))
const LIST = /:(?:dev\/)?(?:tests-)?work\.md|:WORK\.md|['"`](?:\.\/)?(?:dev\/)?(?:tests-)?work\.md['"`]|['"`](?:\.\/)?WORK\.md['"`]/

// The lines that may name the file, and why (path, a part of the line)
const ALLOWED = [
  ['runner/ts/buildworld.mjs', 'testsSection(', 'the build prompt\'s paste of WORK.md\'s rules'],
  ['runner/ts/fix.ts', "WORK.md's Rules for building", 'the fix prompt names the rules, no file is read'],
  ['devboard/hooks/reader/shipping.ts', "'WORK.md'", 'reads a commit\'s file names, not the file'],
  ['runner/ts/releasetime.mjs', "'WORK.md'", 'the paths a release never ships, not the file'],
]

const REMOVE = /remove-[\w<>*-]*\.txt/

const code = (line) => line.replace(/\s\/\/ .*$/, '')
const comment = (line) => /^(\/\/|#|\*)/.test(line.trim())

function files(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    if (e.name === 'tests' || e.name === 'node_modules') return []
    const path = join(dir, e.name)
    if (e.isDirectory()) return files(path)
    return /\.(ts|tsx|mjs|sh)$/.test(e.name) ? [path] : []
  })
}

test('no runner or board code opens WORK.md, dev/work.md or dev/tests-work.md', () => {
  const found = []
  for (const path of [...files(join(DEV, 'runner')), ...files(join(DEV, 'devboard/hooks'))]) {
    const name = relative(DEV, path)
    readFileSync(path, 'utf8').split('\n').forEach((line, n) => {
      if (comment(line) || !LIST.test(code(line))) return
      if (ALLOWED.some(([file, part]) => file === name && line.includes(part))) return
      found.push(`${name}:${n + 1}: ${line.trim()}`)
    })
  }
  assert.deepEqual(found, [])
})

test('no runner or board code names an inbox remove-*.txt file', () => {
  const found = []
  for (const path of [...files(join(DEV, 'runner')), ...files(join(DEV, 'devboard/hooks'))]) {
    readFileSync(path, 'utf8').split('\n').forEach((line, n) => {
      if (!comment(line) && REMOVE.test(code(line))) found.push(`${relative(DEV, path)}:${n + 1}: ${line.trim()}`)
    })
  }
  assert.deepEqual(found, [])
  assert.ok(REMOVE.test("join(inbox, 'remove-old.txt')"))
})

test('the guard catches a list file named in code', () => {
  for (const line of ["git('show', 'origin/main:WORK.md')", "const f = 'dev/tests-work.md'", "join(t, './work.md')"]) {
    assert.ok(LIST.test(line), line)
  }
})
