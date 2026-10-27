// WORK.md is the rules file: no item line and no list section may come back into it (the maintainer, 2026-10-27:
// "I don't want stray items spawning in work.md"). Items live in the queue folders only.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/rulesonly.test.mjs
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { test } from 'node:test'

const ITEM = /^\s*(?:\d+\.|-|\*)\s+\*\*.+?\*\*\s*\*\((?:XS|S|M|L|XL) · /m
const SECTION = /^#{2,3} (?:Inbox|Next|In progress|Waiting|Done|Queue|Bugs)\b/m
const NEXT = /^Next( bug)?:/m

const holdsNone = (path) => {
  const text = readFileSync(path, 'utf8')
  assert.doesNotMatch(text, ITEM, `${path} holds an item line`)
  assert.doesNotMatch(text, SECTION, `${path} holds a list section`)
  assert.doesNotMatch(text, NEXT, `${path} holds a Next line`)
}

test('WORK.md holds no item and no list section', () => {
  holdsNone(new URL('../../../../WORK.md', import.meta.url))
})

test('dev/work.md and dev/tests-work.md hold none either', () => {
  for (const name of ['work.md', 'tests-work.md']) {
    const path = new URL(`../../../${name}`, import.meta.url)
    if (existsSync(path)) holdsNone(path)
  }
})

test('the guard catches one', () => {
  assert.match('- **A.** *(S · bug)* x', ITEM)
  assert.match('3. **B.** *(M · feature)* y', ITEM)
})
