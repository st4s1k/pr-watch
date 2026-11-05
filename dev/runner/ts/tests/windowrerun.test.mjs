// The window part of the check (devboard/check.sh window): a failed nextest run reruns the tests it named, once, alone; a test
// that passes then is a flake, a line in flaky.log, and the part passes (the maintainer, 2026-11-05: a rerun once, as the
// Rust check does). A made-up cargo in a temp folder; nothing real is built.
// Run by node's own test runner (devboard/check.sh runner).
import assert from 'node:assert/strict'
import { chmodSync, existsSync, readFileSync, writeFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'
import { tempDir } from './tempdir.mjs'

const CHECK = join(dirname(fileURLToPath(import.meta.url)), '../../../devboard/check.sh')

// A cargo whose nextest run fails on `prw-dev::live a_flake` unless it is asked for that test alone with -E, and fails again
// there when `again` is set; the doctests pass
function check(it, again) {
  const dir = tempDir(it, 'windowrerun')
  const cargo = join(dir, 'cargo')
  writeFileSync(cargo, `#!/bin/sh
case "$*" in
  *--doc*) exit 0 ;;
  *-E*) echo "$*" >> "${dir}/asked"; ${again ? 'echo "        FAIL [   0.1s] prw-dev::live a_flake"; exit 1' : 'exit 0'} ;;
  *) echo "        FAIL [   0.1s] prw-dev::live a_flake"; exit 1 ;;
esac
`)
  chmodSync(cargo, 0o755)
  const flaky = join(dir, 'flaky.log')
  const ran = spawnSync(CHECK, ['--no-update', 'window'], {
    encoding: 'utf8',
    env: { ...process.env, CARGO: cargo, PRW_FLAKY_LOG: flaky, TMPDIR: dir },
  })
  return { ran, dir, flaky }
}

test('a test that fails, then passes alone, is named in flaky.log and the part passes', (it) => {
  const { ran, dir, flaky } = check(it, false)
  assert.equal(ran.status, 0, ran.stdout + ran.stderr)
  assert.match(readFileSync(join(dir, 'asked'), 'utf8'), /binary_id\(=prw-dev::live\) & test\(=a_flake\)/)
  assert.match(readFileSync(flaky, 'utf8'), /^\d{4}-\d\d-\d\d \d\d:\d\d \S+ prw-dev::live::a_flake\n$/)
})

test('a test that fails again alone fails the part and names nothing', (it) => {
  const { ran, flaky } = check(it, true)
  assert.equal(ran.status, 1, ran.stdout)
  assert.match(ran.stdout, /FAIL {2}window/)
  assert.equal(existsSync(flaky), false)
})
