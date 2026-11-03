// What a `prw <words> --json` run gave (runner/ts/prw.ts) on made-up runs: its JSON, or the one reason it gave none.
// Run by node's own test runner (devboard/check.sh runner):
//   node --no-warnings runner/ts/tests/prw.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { readOf } from '../prw.ts'

const WORDS = ['mac-waits', '--json']
const ran = (extra) => ({ status: 0, stdout: '{"version":1,"waits":[]}', stderr: '', ...extra })

test('a good run gives its JSON', () => {
  assert.deepEqual(readOf(WORDS, ran()), { json: { version: 1, waits: [] } })
})

test('each failure has its reason', () => {
  assert.deepEqual(readOf(WORDS, ran({ error: { code: 'ENOENT' } })), { failed: 'prw is not found' })
  assert.deepEqual(readOf(WORDS, ran({ error: { code: 'ETIMEDOUT', message: 'too slow' } })),
    { failed: 'prw mac-waits --json did not run (too slow)' })
  assert.deepEqual(readOf(WORDS, ran({ status: 2, stderr: '\nbad word\nmore' })), { failed: 'prw mac-waits --json failed (exit 2): bad word' })
  assert.deepEqual(readOf(WORDS, ran({ stdout: 'usage: prw' })), { failed: 'prw mac-waits --json printed no JSON' })
  assert.deepEqual(readOf(WORDS, ran({ stdout: '{"version":2}' })), { failed: 'prw mac-waits --json is version 2, the dev tools read 1' })
})
