// The health check's verdict (run-queue.sh health-check, runner/ts/healthcheck.ts): green only when all three answer,
// red since the first check that found it red (kept while it stays red), the cached record used while it is young
// enough, its one line, and the GitHub host read from the clone's origin. Made-up records only. Run by node's own test
// runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fresh, healthLine, hostOf, nextHealth } from '../healthcheck.ts'

const AT = new Date(2026, 9, 7, 17, 32, 5)
const LATER = new Date(2026, 9, 7, 17, 40, 0)

test('green when all answer; red since the first red check, kept while it stays red', () => {
  assert.deepEqual(nextHealth([], {}, AT), { green: true, at: '2026-10-07T17:32:05', failing: [], red_since: null })
  const red = nextHealth(['GitHub'], { green: true, red_since: null }, AT)
  assert.deepEqual(red, { green: false, at: '2026-10-07T17:32:05', failing: ['GitHub'], red_since: '2026-10-07T17:32:05' })
  const still = nextHealth(['GitHub', "Claude's login"], red, LATER)
  assert.deepEqual([still.at, still.red_since], ['2026-10-07T17:40:00', '2026-10-07T17:32:05'])
  assert.equal(nextHealth([], still, LATER).red_since, null)
  assert.equal(healthLine(still), "red: GitHub, Claude's login not answering since 17:32")
  assert.equal(healthLine(nextHealth([], {}, AT)), 'green')
})

test('--cached N: the record is used while younger than N seconds', () => {
  const h = nextHealth([], {}, AT)
  assert.equal(fresh(h, new Date(AT.getTime() + 89000), 90), true)
  assert.equal(fresh(h, new Date(AT.getTime() + 91000), 90), false)
  assert.equal(fresh({}, AT, 90), false)                          // none written: checked now
})

test("the GitHub host: from the clone's origin, github.com when there is none", () => {
  assert.equal(hostOf('git@github.example.com:owner/repo.git'), 'github.example.com')
  assert.equal(hostOf('https://github.com/owner/repo'), 'github.com')
  assert.equal(hostOf('ssh://git@ghe.corp:22/owner/repo'), 'ghe.corp')
  assert.equal(hostOf(''), 'github.com')
})
