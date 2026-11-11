// The page tests among a commit's files (runner/ts/covered.ts; the tools runner refuses them): a Rust test file whose text has
// browser::, never browser_group.rs, which only names the marker. The coverage check before a push is Rust's
// (board-window/tests/ship.rs). Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pageTests } from '../covered.ts'

const PAGE = 'crates/prw/tests/testsuite/x.rs'

test('a page test has browser:: in its text; a plain test, browser_group.rs and a removed file are none', () => {
  const text = { [PAGE]: 'browser::x', 'crates/prw/tests/y.rs': 'plain', 'crates/prw/tests/testsuite/browser_group.rs': 'browser:: is the marker',
    'crates/prw/tests/gone.rs': null, 'dashboard/ui/x.js': 'browser::x' }
  assert.deepEqual(pageTests(Object.keys(text), (f) => text[f]), [PAGE])
})
