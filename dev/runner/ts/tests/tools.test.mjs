// The dev side's tools all run in Rust (runner/ts/tools/ is gone): a wrong name still says cli.mjs's usage. And the
// ratchet's list (specs/ts-kept.txt) names only files that are there. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const TS = fileURLToPath(new URL('..', import.meta.url))

test('a wrong name says the usage and exits 2', () => {
  const ran = spawnSync(process.execPath, ['--no-warnings', join(TS, 'cli.mjs'), 'no-such-thing'], { encoding: 'utf8' })
  assert.equal(ran.status, 2)
  assert.match(ran.stderr, /^usage: node runner\/ts\/cli\.mjs ready \[file\]/)
  assert.match(ran.stderr, /run-queue\.sh help: what each does\n$/)
})

test('the kept Python of specs/ts-kept.txt is all there', () => {
  const repo = join(TS, '..', '..', '..')
  const kept = readFileSync(join(repo, 'dev', 'specs', 'ts-kept.txt'), 'utf8').split('\n').filter(Boolean)
  assert.equal(kept.length, 10)
  assert.deepEqual(kept.filter((p) => !existsSync(join(repo, p))), [])
})
