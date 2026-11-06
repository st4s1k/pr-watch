// The files a release would give users, read from git (runner/ts/releasetime.mjs shippedSince) in a made-up repo:
// those changed since the newest tag and kept by `shipped`.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { releaseClock } from '../releasetime.mjs'

const git = (repo, ...args) => spawnSync('git', ['-C', repo, '-c', 'user.name=t', '-c', 'user.email=t@t', ...args], { encoding: 'utf8' })
const put = (repo, path, text) => {
  mkdirSync(dirname(join(repo, path)), { recursive: true })
  writeFileSync(join(repo, path), text)
}
const world = () => {
  const repo = mkdtempSync(join(tmpdir(), 'releasetime.'))
  git(repo, 'init', '-q')
  put(repo, 'dashboard/a.js', '1')
  put(repo, 'dev/a.ts', '1')
  git(repo, 'add', '-A')
  git(repo, 'commit', '-qm', 'first')
  git(repo, 'tag', 'v1.0.0')
  return repo
}
const change = (repo, ...paths) => {
  for (const p of paths) put(repo, p, 'changed')
  git(repo, 'add', '-A')
  git(repo, 'commit', '-qm', 'next')
}

test('only dev/ changed since the newest tag: no file; an app file too: just that one', () => {
  const repo = world()
  try {
    change(repo, 'dev/a.ts')
    assert.deepEqual(releaseClock(repo).shippedSince('HEAD'), [])
    change(repo, 'dashboard/a.js')
    assert.deepEqual(releaseClock(repo).shippedSince('HEAD'), ['dashboard/a.js'])
  } finally {
    rmSync(repo, { recursive: true, force: true })
  }
})

test('the tests, the dev tools, the plugins and the notes for sessions ship nothing; the app, the program and the skills do', () => {
  const repo = world()
  try {
    change(repo, 'tests/looks/a.png', 'dev/b.ts', 'plugins/x/y.md', 'WORK.md', 'DECISIONS.md')
    assert.deepEqual(releaseClock(repo).shippedSince('HEAD'), [])
    change(repo, 'crates/prw/src/main.rs', 'skills-prw/pr-fix/SKILL.md', 'README.md')
    assert.deepEqual(releaseClock(repo).shippedSince('HEAD'), ['README.md', 'crates/prw/src/main.rs', 'skills-prw/pr-fix/SKILL.md'])
  } finally {
    rmSync(repo, { recursive: true, force: true })
  }
})
