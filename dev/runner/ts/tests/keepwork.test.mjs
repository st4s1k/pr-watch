// keepWork (runner/ts/keepwork.mjs): a folder with an unresolved conflict is kept on a stopped/ branch and left clean.
//   node --test runner/ts/tests/keepwork.test.mjs
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { keepWork } from '../keepwork.mjs'

const sh = (dir, ...a) => execFileSync('git', ['-C', dir, '-c', 'user.name=t', '-c', 'user.email=t@t', ...a], { encoding: 'utf8' })

test('a folder with an unmerged path is kept on a branch and left clean', () => {
  const dir = mkdtempSync(join(tmpdir(), 'keepwork-'))
  sh(dir, 'init', '-q', '-b', 'main')
  writeFileSync(join(dir, 'f.txt'), 'base\n')
  sh(dir, 'add', '-A'); sh(dir, 'commit', '-q', '-m', 'base')
  sh(dir, 'checkout', '-q', '-b', 'other')
  writeFileSync(join(dir, 'f.txt'), 'other\n'); sh(dir, 'commit', '-qam', 'other')
  sh(dir, 'checkout', '-q', 'main')
  writeFileSync(join(dir, 'f.txt'), 'main\n'); sh(dir, 'commit', '-qam', 'main')
  assert.throws(() => sh(dir, 'merge', 'other'))     // conflict left in f.txt
  writeFileSync(join(dir, 'new.txt'), 'new\n')
  const kept = keepWork(dir, 'bugs', 'Stop')
  assert.ok(kept.ok && kept.branch.startsWith('stopped/bugs-'))
  assert.equal(sh(dir, 'status', '--porcelain'), '')
  assert.match(sh(dir, 'show', `${kept.branch}:f.txt`), /<<<<<<</)
  rmSync(dir, { recursive: true, force: true })
})
