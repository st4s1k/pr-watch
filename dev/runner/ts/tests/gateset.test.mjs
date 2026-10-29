// run-queue.sh gate-set (tools/gate-set.mjs): state/gate.json written whole, the change over what it held. Two writes
// leave one whole file; a wrong mode or a non-object writes nothing. A temp folder only.
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { setGate } from '../tools/gate-set.mjs'
import { tempDir } from './tempdir.mjs'

const read = (state) => JSON.parse(readFileSync(join(state, 'gate.json'), 'utf8'))

test('the file whole after two writes: the second keeps what the first set and the file held', (it) => {
  const state = tempDir(it, 'gateset')
  writeFileSync(join(state, 'gate.json'), JSON.stringify({ mode: 'calendar', points: 7, budget: 40 }))
  setGate(state, { mode: 'auto' })
  assert.deepEqual(read(state), { mode: 'auto', points: 7, budget: 40 })
  setGate(state, { points: 9 })
  assert.deepEqual(read(state), { mode: 'auto', points: 9, budget: 40 })
  assert.equal(existsSync(join(state, 'gate.json.tmp')), false)
})

test('no file yet, or a half-written one: the change alone', (it) => {
  const state = tempDir(it, 'gateset')
  setGate(state, { mode: 'auto-daily' })
  assert.deepEqual(read(state), { mode: 'auto-daily' })
  writeFileSync(join(state, 'gate.json'), '{"mode": "cal')
  setGate(state, { mode: 'whole' })
  assert.deepEqual(read(state), { mode: 'whole' })
})

test('a mode the gate does not know, or no object, writes nothing', (it) => {
  const state = tempDir(it, 'gateset')
  mkdirSync(state, { recursive: true })
  assert.throws(() => setGate(state, { mode: 'sometimes' }), /mode is one of/)
  assert.throws(() => setGate(state, [1]), /usage/)
  assert.equal(existsSync(join(state, 'gate.json')), false)
})
