// The personal and company strings check (tests/strings.sh), as the tools meet it: the pre-commit hook
// (dev/git-hooks/pre-commit) refuses a commit whose staged file has one and names the file and the line; a clean
// commit passes; the user id is one only as a number of its own. Found 2026-10-15: nine dev/ files gained such strings
// and nothing in the tools said so. All in a temp repo with copies of the script and the hook; the words are put
// together here, so this file has none. It was devboard/tests/test_strings.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { cpSync, mkdtempSync, realpathSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { cleanEnv, TOOLS, write } from './homekit.mjs'

const USER_ID = '5' + '01'                           // the user id, as a number of its own
const NAME = 'Stan' + 'islav'                        // a name from a note

test('the pre-commit hook refuses a staged name or the user id, naming file and line; a clean commit passes', (it) => {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), 'strings.')))
  it.after(() => rmSync(dir, { recursive: true, force: true }))
  const env = { ...cleanEnv(), HOME: dir, GIT_AUTHOR_NAME: 'x', GIT_AUTHOR_EMAIL: 'a@b.c', GIT_COMMITTER_NAME: 'x',
    GIT_COMMITTER_EMAIL: 'a@b.c' }
  const git = (...args) => spawnSync('git', ['-C', dir, ...args], { encoding: 'utf8', env })
  cpSync(join(dirname(TOOLS), 'tests', 'strings.sh'), join(dir, 'tests', 'strings.sh'))
  cpSync(join(TOOLS, 'git-hooks', 'pre-commit'), join(dir, 'dev', 'git-hooks', 'pre-commit'))
  git('init', '-q')
  git('config', 'core.hooksPath', 'dev/git-hooks')
  git('add', '-A')
  git('commit', '-q', '-m', 'start', '--no-verify')
  const commit = (path, text) => {
    write(join(dir, path), text)
    git('add', path)
    return git('commit', '-q', '-m', 'change')
  }
  assert.equal(commit('dev/notes/a.md', 'nothing here\n').status, 0)
  const refused = commit('dev/notes/b.md', `fine\nasked ${NAME} today\n`)
  assert.notEqual(refused.status, 0)
  assert.ok((refused.stdout + refused.stderr).includes('dev/notes/b.md:2:'), refused.stdout + refused.stderr)
  git('reset', '-q', '--hard')
  assert.notEqual(commit('dev/a.txt', `PID = ${USER_ID}\n`).status, 0)
  git('reset', '-q', '--hard')
  assert.equal(commit('dev/b.txt', `N = 1${USER_ID}2\n`).status, 0)   // inside a longer number it passes
  assert.equal(git('log', '--oneline').stdout.split('\n').filter(Boolean).length, 3)
})
