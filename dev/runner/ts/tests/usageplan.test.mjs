// usage.ts on a plan with no 5-hour limit: Anthropic's answer has no five_hour (missing or null); the week is read, the
// plain run has no 5-hour phrase, nothing fails.
//   node --test runner/ts/tests/usageplan.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { DAY, iso, usageCase } from './usagekit.mjs'
import { live, main } from '../../../usage/usage.ts'

for (const [name, five] of [['missing', {}], ['null', { five_hour: null }]]) {
  test(`five_hour ${name}: the week is read, no 5-hour window`, async (it) => {
    const c = usageCase(it)
    mkdirSync(join(c.d, 'usage'), { recursive: true })
    const reset = c.now + 2 * DAY
    const fetchUsage = async () => ({ ...five, seven_day: { utilization: 99.0, resets_at: iso(reset) } })
    const real = await live(c.world({ fetchUsage }), c.now)
    assert.equal(real.week, 99)
    assert.equal(real.window, null)
    assert.equal(real.windowReset, null)
  })

  test(`five_hour ${name}: the plain run says the week and no 5 h window`, async (it) => {
    const c = usageCase(it)
    mkdirSync(join(c.d, 'usage'), { recursive: true })
    const fetchUsage = async () => ({ ...five, seven_day: { utilization: 99.0, resets_at: iso(c.now + 2 * DAY) } })
    const out = []
    await main([], c.world({ fetchUsage, out: (l) => out.push(l) }))
    const line = out.join('\n')
    assert.match(line, /99 % of the week/)
    assert.doesNotMatch(line, /5 h window/)
  })
}
