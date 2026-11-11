// The light-process lines (the maintainer, 2026-10-22: "is our development too 'right', this is a pet project after
// all"): each prompt that writes, plans or builds an item carries its line. The groom's: board-window/tests/groomrun.rs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = (name) => readFileSync(new URL(`../../${name}`, import.meta.url), 'utf8')
const SHORT = /about 10 lines/

test('the plan, build and tools prompts say items are short and an XL is split', () => {
  for (const f of ['prompt-plan.md', 'prompt.md', 'prompt-tools.md']) assert.match(read(f), /XL is split|XL item is split/, f)
  for (const f of ['prompt.md', 'prompt-tools.md']) assert.match(read(f), SHORT, f)
})

test('the app builds test only pushes, merges, replies and state; the tools builds where a break stops a runner', () => {
  for (const f of ['prompt-plan.md']) {
    assert.match(read(f), /pushes, merges, replies and state; none for looks/, f)
  }
  assert.match(read('prompt-tools.md'), /break stops a runner or loses work.*none for the board's or the runner's looks/)
})

test('new app code goes in its feature crate under crates/features/', () => {
  for (const f of ['prompt.md', 'prompt-plan.md']) {
    assert.match(read(f), /crates\/features\//, f)
  }
})

test('the build and tools prompts run sonar-check and end the message with Sonar:', () => {
  for (const f of ['prompt.md', 'prompt-tools.md']) {
    const s = read(f)
    assert.match(s, /run-queue\.sh sonar-check/, f)
    assert.match(s, /Sonar: clean/, f)
    assert.match(s, /two rounds/, f)
  }
  assert.match(read('prompt-tools.md'), /never run a run-queue\.sh command \(start, stop,\s+ship, push, park, \.\.\.\) but sonar-check/)
})
