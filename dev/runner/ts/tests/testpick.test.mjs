// What the tests job runs on a release (runner/ts/testpick.ts): when the night's run is due, the crates a release's changed
// files belong to and their dependents, and the plan of a run. The loop that uses them: testsloop.test.mjs; the real
// world (git, cargo metadata): testsreal.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { cratesOf, lastNight, nightDue, planRun } from '../testpick.ts'

const AT = (d, h, m = 0) => new Date(2026, 9, d, h, m)

test("the night's run is due from 02:00, once: one ended since the last 02:00 is the night's", () => {
  assert.deepEqual([lastNight(AT(8, 2)), lastNight(AT(8, 1, 59)), lastNight(AT(8, 23, 59))], [AT(8, 2), AT(7, 2), AT(8, 2)])
  assert.equal(nightDue(AT(8, 2), AT(7, 3)), true)
  assert.equal(nightDue(AT(8, 1, 59), AT(7, 3)), false)
  assert.equal(nightDue(AT(8, 14), AT(8, 2, 40)), false)
  assert.equal(nightDue(AT(8, 14), null), true)     // none ever
  assert.equal(nightDue(AT(10, 9), AT(7, 3)), true) // nights the Mac slept through: one run
})

const PKGS = [
  { name: 'prw-core', dir: 'crates/core', lib: true, deps: [] },
  { name: 'prw-cards', dir: 'crates/features/cards', lib: true, deps: ['prw-core'] },
  { name: 'prw', dir: 'crates/prw', lib: true, deps: ['prw-cards', 'prw-core'] },
  { name: 'prw-lone', dir: 'crates/lone', lib: false, deps: [] },
]

test('a changed file: its crate and every crate that depends on it, sorted; the rest none', () => {
  assert.deepEqual(cratesOf(['crates/features/cards/src/a.rs'], PKGS), ['prw', 'prw-cards'])
  assert.deepEqual(cratesOf(['crates/core/src/a.rs', 'crates/lone/x.rs'], PKGS), ['prw', 'prw-cards', 'prw-core', 'prw-lone'])
  assert.deepEqual(cratesOf(['dev/b.ts'], PKGS), [])
  for (const f of ['skills-prw/writing-std/SKILL.md', 'dashboard/ui/api.js', 'dev/notes/controls-list.md', 'bin/release.sh', 'docs/a.md']) {
    assert.deepEqual(cratesOf([f], PKGS), ['prw'], f)
  }
  assert.deepEqual(cratesOf([], PKGS), [])
})

test('the whole workspace (null): Cargo.lock, the root Cargo.toml, a crates/ file in no package, no package list', () => {
  assert.equal(cratesOf(['Cargo.lock'], PKGS), null)
  assert.equal(cratesOf(['docs/a.md', 'Cargo.toml'], PKGS), null)
  assert.equal(cratesOf(['crates/new/src/a.rs'], PKGS), null)
  assert.equal(cratesOf(['crates/core/a.rs'], null), null)
})

test("a run's plan: the night's when due or nothing tested yet, else the changed files' crates", () => {
  const w = { changedSince: () => ['crates/features/cards/a.rs'], packages: () => PKGS }
  assert.deepEqual(planRun(w, 'sha', 'v1', true), { kind: 'nightly', packages: null, said: "the full suite, the night's run" })
  assert.equal(planRun(w, 'sha', '', false).kind, 'nightly')
  assert.deepEqual(planRun(w, 'sha', 'v1', false), { kind: 'changed', packages: ['prw', 'prw-cards'],
    said: "the changed files' tests (1 file since v1: prw prw-cards)" })
  const docs = { ...w, changedSince: () => ['dev/b.ts'] }
  assert.deepEqual(planRun(docs, 'sha', 'v1', false).packages, [])
  const skills = { ...w, changedSince: () => ['skills-prw/writing-std/SKILL.md'] }
  assert.deepEqual(planRun(skills, 'sha', 'v1', false).packages, ['prw'])
  assert.equal(planRun({ ...w, changedSince: () => null }, 'sha', 'v1', false).packages, null)
})
