// usage/limit-alert.mjs: one notification when the week's limit really blocks (the week locked, or a runner session
// logging a usage limit after it started), then it ends; 100 % alone, or a limit logged before it started, is no block.
// A made-up Anthropic and a temp queue.log: no notification, no network.
//   node --test runner/ts/tests/usagelimit.test.mjs
import assert from 'node:assert/strict'
import { appendFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { limitAlert } from '../../../usage/limit-alert.mjs'
import { tempDir } from './tempdir.mjs'

// limit-alert over `log` with Anthropic saying `weeks` one look after another, `between` run at each wait: what it told
function watch(log, weeks, between = () => {}) {
  const told = []
  let look = 0
  const fetchUsage = async () => ({ seven_day: weeks[Math.min(look++, weeks.length - 1)] })
  return limitAlert(log, { fetchUsage, sleep: async () => between(look), tell: (text) => told.push(text) }).then((code) => [code, told])
}

test('the week locked: told once, with its reason', async (it) => {
  const log = join(tempDir(it, 'limit'), 'queue.log')
  writeFileSync(log, '2026-10-07 10:00 a usage limit long ago\n')        // before it started: not counted
  const [code, told] = await watch(log, [{ utilization: 100 }, { utilization: 100, locked_reason: 'weekly' }])
  assert.equal(code, 0)
  assert.deepEqual(told, ["the week's limit is reached (weekly); press Full reset to go on"])
})

test('a runner session hitting the limit after it started: told once', async (it) => {
  const log = join(tempDir(it, 'limit'), 'queue.log')
  writeFileSync(log, '')
  const [, told] = await watch(log, [{ utilization: 99 }], (look) => {
    if (look === 2) appendFileSync(log, "2026-10-07 11:00 [bugs] You've hit your weekly limit\n")
  })
  assert.deepEqual(told, ['a runner session hit the usage limit; press Full reset to go on'])
})
