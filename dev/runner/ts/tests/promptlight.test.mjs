// The light-process lines (the maintainer, 2026-10-22: "is our development too 'right', this is a pet project after
// all"): each prompt that writes, plans or builds an item carries its line.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { groomPrompt } from '../groom.ts'

const read = (name) => readFileSync(new URL(`../../${name}`, import.meta.url), 'utf8')
const SHORT = /about 10 lines/

test('the groom prompt of both scopes: items are short, an XL is split, a loose file or a raised cap is asked', () => {
  for (const scope of ['queues', 'tools']) {
    const p = groomPrompt('/t', '/r', scope, ['A'])
    assert.match(p, SHORT)
    assert.match(p, /XL is split/)
    assert.match(p, /tests\/architecture\.json/)
    assert.match(p, /bin\/<feature>\//)
  }
})

test('the plan, build and tools prompts say items are short and an XL is split', () => {
  for (const f of ['prompt-plan.md', 'prompt.md', 'prompt-tools.md']) assert.match(read(f), /XL is split|XL item is split/, f)
  for (const f of ['prompt.md', 'prompt-tools.md']) assert.match(read(f), SHORT, f)
})

test('the app builds test only pushes, merges, replies and state; the tools builds where a break stops a runner', () => {
  for (const f of ['prompt.md', 'prompt-cloud-app.md', 'prompt-plan.md']) {
    assert.match(read(f), /pushes, merges, replies and state; none for looks/, f)
  }
  assert.match(read('prompt-tools.md'), /break stops a runner or loses work.*none for the board's or the runner's looks/)
})

test('new app code goes in bin/<feature>/ and tests/architecture.json is never raised', () => {
  for (const f of ['prompt.md', 'prompt-plan.md']) {
    const s = read(f)
    assert.match(s, /bin\/<feature>\//, f)
    assert.match(s, /under 200 lines moves into its plugin/, f)
    assert.match(s, /never raise\s+tests\/architecture\.json/, f)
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
