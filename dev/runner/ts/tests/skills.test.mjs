// The dev skills load into every dev chat request: progress is typed-only, the others keep their words short.
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { test } from 'node:test'

const dir = new URL('../../../skills/', import.meta.url)
const head = (name) => readFileSync(new URL(`${name}/SKILL.md`, dir), 'utf8').split('\n---')[0]
const field = (h, key) => (h.match(new RegExp(`^${key}: (.*)$`, 'm')) || [, ''])[1]

test('progress is typed-only', () => {
  assert.match(head('progress'), /^disable-model-invocation: true$/m)
})

test('every other dev skill: description plus when_to_use at most 400 characters', () => {
  for (const name of readdirSync(dir).filter((n) => n !== 'progress')) {
    const h = head(name)
    const n = field(h, 'description').length + field(h, 'when_to_use').length
    assert.ok(n <= 400, `${name}: ${n} characters`)
  }
})
