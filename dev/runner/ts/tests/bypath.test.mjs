// Scripts run by their path: each tracked file under dev/ that starts with a #! line is executable in git (100755),
// and each script the runners' texts name by its full path ({TOOLS}/<path>.sh or .py in runner/*.md) is tracked and
// starts with one, so a build session's shell runs it as written; run-queue.sh most of all, which every hook, merge
// driver and prompt calls by its path. On 2026-10-08 a bug build ran `<tools>/runner/ship.py …` as the prompt says and
// got "permission denied": ship.py was 100644 since its first commit. Run by node's own test runner
// (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const T = fileURLToPath(new URL('../../..', import.meta.url)).replace(/\/$/, '')   // the tools root: dev/
const BY_PATH = /\{TOOLS\}\/([\w./-]+?\.(?:py|sh))\b/g   // a script named by its full path (the runner fills {TOOLS} in)

// Each tracked file's mode in git's index (100755, 100644), by its path under dev/
function modes() {
  const listing = spawnSync('git', ['-C', T, 'ls-files', '-s', '.'], { encoding: 'utf8' }).stdout
  return new Map(listing.split('\n').filter(Boolean).map((line) => [line.split('\t')[1] ?? '', line.split(' ')[0] ?? '']))
}

const hashBang = (path) => {
  try {
    return readFileSync(join(T, path)).subarray(0, 2).toString() === '#!'
  } catch {
    return false
  }
}

test('run-queue.sh is executable in git', () => {
  assert.equal(modes().get('run-queue.sh'), '100755')
})

test('every script named by its path in runner/ is tracked and starts with a #!', () => {
  const tracked = modes()
  for (const name of readdirSync(join(T, 'runner')).filter((n) => n.endsWith('.md'))) {
    for (const [, path] of readFileSync(join(T, 'runner', name), 'utf8').matchAll(BY_PATH)) {
      assert.ok(tracked.has(path), `runner/${name} runs ${path}, which git does not track`)
      assert.ok(hashBang(path), `runner/${name} runs ${path} by its path; it has no #! line`)
    }
  }
})

test('every tracked file with a #! is executable in git', () => {
  const plain = [...modes()].filter(([path, mode]) => mode === '100644' && existsSync(join(T, path)) && hashBang(path))
    .map(([path]) => path)
  assert.deepEqual(plain, [], 'these start with #! but are 100644 in git: git update-index --chmod=+x them')
})
