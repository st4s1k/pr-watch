// The usage writer clears the leftovers of an earlier write that died: its *.tmp files over an hour old (a younger one
// may be a write under way). Run:
//   node --test runner/ts/tests/usagetmp.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, utimesSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { usageWorld } from '../../../usage/usageworld.mjs'
import { tempDir } from './tempdir.mjs'

test('a write removes the old tmp files beside it and keeps a young one', (t) => {
  const tools = tempDir(t, 'usagetmp')
  const dir = join(tools, 'usage')
  mkdirSync(dir)
  const tmp = (name, minutesOld) => {
    writeFileSync(join(dir, name), '')
    const at = new Date(Date.now() - minutesOld * 60_000)
    utimesSync(join(dir, name), at, at)
  }
  tmp('x.json.1.tmp', 120)
  tmp('x.json.2.tmp', 10)
  tmp('y.json.3.tmp', 120)                          // another file's: left
  usageWorld({ tools }).replace(join(dir, 'x.json'), '{}')
  assert.deepEqual([existsSync(join(dir, 'x.json.1.tmp')), existsSync(join(dir, 'x.json.2.tmp')), existsSync(join(dir, 'y.json.3.tmp'))],
    [false, true, true])
  assert.ok(existsSync(join(dir, 'x.json')))
})
