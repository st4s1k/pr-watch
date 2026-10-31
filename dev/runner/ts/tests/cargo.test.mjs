// The cargo check before a push (runner/ts/cargo.ts) on a made-up world: a commit that touches no rust/ file runs
// nothing; one that does runs cargo fmt, clippy and test in the fix folder and names the steps that fail.
//   node --no-warnings --test runner/ts/tests/cargo.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { cargoCheck, CARGO_MISSING } from '../cargo.ts'
import { runCargo } from '../cargoworld.mjs'

const SHA = 'abcdef1234567'

function world(files, failing = [], tree = true) {
  const w = {
    ran: [], said: [],
    changed: () => files,
    fixTree: () => tree,
    cargoLog: (sha) => `/t/sessions/cargo-${sha.slice(0, 7)}.log`,
    cargo: (sha, log) => {
      w.ran.push([sha, log])
      return failing
    },
    say: (line) => w.said.push(line),
  }
  return w
}

test('no rust/ file changed: cargo does not run', () => {
  const w = world(['bin/x.py', 'tests/test_x.py'])
  assert.deepEqual(cargoCheck(w, SHA), { bad: [], log: '' })
  assert.deepEqual(w.ran, [])
})

test('a rust/ file changed and all pass: no step named, the log kept', () => {
  const w = world(['rust/src/main.rs'])
  assert.deepEqual(cargoCheck(w, SHA), { bad: [], log: '' })
  assert.deepEqual(w.ran, [[SHA, '/t/sessions/cargo-abcdef1.log']])
  assert.ok(w.said.some((l) => l.includes('abcdef1 passes cargo')))
  assert.ok(w.said.some((l) => l.includes('abcdef1 runs cargo')))
})

test('fmt fails: the step is named with the log', () => {
  const w = world(['rust/src/lib.rs'], ['fmt'])
  assert.deepEqual(cargoCheck(w, SHA), { bad: ['fmt'], log: '/t/sessions/cargo-abcdef1.log' })
  assert.ok(w.said.some((l) => l.includes('abcdef1 fails cargo: fmt')))
})

test('clippy fails: the step is named', () => {
  const w = world(['rust/Cargo.toml'], ['clippy'])
  assert.deepEqual(cargoCheck(w, SHA).bad, ['clippy'])
})

test('the fix folder cannot be put at the commit: null, nothing run', () => {
  const w = world(['rust/src/lib.rs'], [], false)
  assert.equal(cargoCheck(w, SHA), null)
  assert.deepEqual(w.ran, [])
  assert.ok(w.said.some((l) => l.includes('could not be put at abcdef1 for cargo')))
})

test('cargo is not installed: null, a line, no fix session to start', () => {
  const w = world(['rust/src/lib.rs'], [CARGO_MISSING])
  assert.equal(cargoCheck(w, SHA), null)
  assert.ok(w.said.some((l) => l.includes('cargo is not installed')))
})

// A stand-in cargo that fails on the step named in FAIL; the steps it ran go to the log
function standIn(t, fail) {
  const dir = mkdtempSync(join(tmpdir(), 'cargo-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  mkdirSync(join(dir, 'fix', 'rust'), { recursive: true })
  const cargo = join(dir, 'cargo')
  writeFileSync(cargo, `#!/bin/sh\necho "ran $1"\n[ "$1" = "${fail}" ] && exit 1\nexit 0\n`)
  chmodSync(cargo, 0o755)
  return { fix: join(dir, 'fix'), log: join(dir, 'sessions', 'cargo.log'), cargo }
}

test('runCargo: the first failing step stops the rest, every step is in the log', (t) => {
  const k = standIn(t, 'clippy')
  assert.deepEqual(runCargo(k.fix, k.log, k.cargo), ['clippy'])
  const log = readFileSync(k.log, 'utf8')
  assert.ok(log.includes('ran fmt') && log.includes('ran clippy') && !log.includes('ran test'))
})

test('runCargo: all pass, none named; no cargo at all names it', (t) => {
  const k = standIn(t, 'nothing')
  assert.deepEqual(runCargo(k.fix, k.log, k.cargo), [])
  assert.ok(readFileSync(k.log, 'utf8').includes('ran test'))
  assert.deepEqual(runCargo(k.fix, k.log, join(k.fix, 'no-cargo')), [CARGO_MISSING])
})
