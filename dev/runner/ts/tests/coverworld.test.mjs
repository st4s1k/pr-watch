// The coverage check's real measuring (runner/ts/coverworld.mjs) on a made-up git folder: a tests/run.sh that runs one
// Python script, a module with one line added on top of origin/main; the lines the script runs are covered, the rest are
// listed as "path:lines". The rules: covered.test.mjs. Run by node's own test runner:
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, renameSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { untestedLines } from '../coverworld.mjs'
import { tempDir } from './tempdir.mjs'

const GIT = { ...process.env, GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t' }
const MODULE = 'def used():\n    return 1\n\ndef unused():\n    return 2\n\nclass K:\n    def go(self):\n        return 3\n'

// A folder with origin/main at the module's first line and HEAD with the functions added; tests/run.sh runs <script>
function folder(t, script) {
  const f = { s: join(tempDir(t, 'coverworld'), 'state'), fix: join(tempDir(t, 'coverfix')) }
  mkdirSync(f.s)
  const git = (...a) => assert.equal(spawnSync('git', ['-C', f.fix, ...a], { env: GIT }).status, 0)
  git('init', '-q')
  mkdirSync(join(f.fix, 'bin'))
  mkdirSync(join(f.fix, 'tests'))
  writeFileSync(join(f.fix, 'bin', 'm.py'), '# top\n')
  git('add', '.')
  git('commit', '-qm', 'base')
  git('update-ref', 'refs/remotes/origin/main', 'HEAD')
  writeFileSync(join(f.fix, 'bin', 'm.py'), '# top\n' + MODULE)
  writeFileSync(join(f.fix, 'tests', 'run.sh'), `#!/bin/bash\n/usr/bin/python3 -B -c '${script}'\n`)
  chmodSync(join(f.fix, 'tests', 'run.sh'), 0o755)
  git('add', '.')
  git('commit', '-qm', 'item')
  return f
}

test('the changed lines no test ran are listed, in ranges; the ones it ran, and blank ones, are not', (t) => {
  const f = folder(t, 'import sys; sys.path.insert(0, "bin"); import m; m.used(); m.K().go()')
  const log = join(f.s, 'tests.log')
  assert.deepEqual(untestedLines(f, ['bin/m.py'], ['test_m'], log), ['bin/m.py:6'])
  assert.ok(!readdirSync(f.s).some((n) => n.startsWith('cover-')))   // its folder is gone after
})

test('a test that runs everything leaves nothing; no test at all leaves every changed code line', (t) => {
  const f = folder(t, 'import sys; sys.path.insert(0, "bin"); import m; m.used(); m.unused(); m.K().go()')
  assert.deepEqual(untestedLines(f, ['bin/m.py'], ['test_m'], join(f.s, 'a.log')), [])
  assert.deepEqual(untestedLines(f, ['bin/m.py'], [], join(f.s, 'b.log')), ['bin/m.py:2-3,5-6,8-10'])
})

test('the lines of a moved file are not listed as new', (t) => {
  const f = folder(t, 'import sys; sys.path.insert(0, "bin"); import n; n.used(); n.unused(); n.K().go()')
  const git = (...a) => assert.equal(spawnSync('git', ['-C', f.fix, ...a], { env: GIT }).status, 0)
  renameSync(join(f.fix, 'bin', 'm.py'), join(f.fix, 'bin', 'n.py'))
  git('add', '.')
  git('commit', '-qm', 'move')
  git('update-ref', 'refs/remotes/origin/main', 'HEAD~1')   // main has the module as bin/m.py
  assert.deepEqual(untestedLines(f, ['bin/n.py'], ['test_n'], join(f.s, 'a.log')), [])
})
