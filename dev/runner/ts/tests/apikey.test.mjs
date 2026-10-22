// The API credit switch (runner/ts/apikey.mjs): the key goes into a session's environment only while state/api-key.on
// exists, a failed or empty keychain read leaves the subscription with one line, and no line ever holds the key.
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { creditUsedUp, withApiKey } from '../apikey.mjs'
import { tempDir } from './tempdir.mjs'

const KEY = 'sk-ant-secret-123'

test('no api-key.on: the environment is untouched and the keychain is not read', (it) => {
  const s = tempDir(it, 'apikey')
  const env = { A: '1' }
  const got = withApiKey(env, s, () => assert.fail('read'))
  assert.equal(got.env, env)
  assert.equal(got.line, '')
})

test('with api-key.on: the key is in the environment, the line does not name it', (it) => {
  const s = tempDir(it, 'apikey')
  writeFileSync(join(s, 'api-key.on'), 'x')
  const env = { A: '1' }
  const got = withApiKey(env, s, () => KEY + '\n'.trim())
  assert.equal(got.env.ANTHROPIC_API_KEY, KEY)
  assert.equal(got.env.A, '1')
  assert.equal(env.ANTHROPIC_API_KEY, undefined)
  assert.equal(got.line, 'session on the API credit')
  assert.ok(!got.line.includes(KEY))
})

test('with api-key.on but an empty or failing keychain: the subscription, one line', (it) => {
  const s = tempDir(it, 'apikey')
  writeFileSync(join(s, 'api-key.on'), 'x')
  for (const read of [() => '', () => { throw new Error(`boom ${KEY}`) }]) {
    const got = withApiKey({}, s, read)
    assert.equal(got.env.ANTHROPIC_API_KEY, undefined)
    assert.match(got.line, /subscription/)
    assert.ok(!got.line.includes(KEY))
  }
})

test('the credit running out takes the flag off once: true for the first, false for the next', (it) => {
  const s = tempDir(it, 'apikey')
  writeFileSync(join(s, 'api-key.on'), 'x')
  assert.equal(creditUsedUp(s), true)
  assert.equal(existsSync(join(s, 'api-key.on')), false)
  assert.equal(creditUsedUp(s), false)
})
