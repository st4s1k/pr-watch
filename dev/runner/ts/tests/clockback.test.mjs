// The hour the clock goes back (2026-10-25, 04:00 summer time to 03:00 winter time): a time in it is read as the later
// one, unless that is still ahead of now.
process.env.TZ = 'Europe/Bucharest'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { local, stamp } from '../../../devboard/hooks/reader/clock.ts'

test('a start at 03:24 read at 03:26 winter time ran 2 min, not 1 h 2 min', () => {
  const now = new Date('2026-10-25T01:26:00Z')   // 03:26 EET
  const at = stamp('2026-10-25 03:24 build', now)
  assert.equal((now.getTime() - at.getTime()) / 60000, 2)
})

test('a time in the repeated hour that is still ahead of now stays the earlier one', () => {
  const now = new Date('2026-10-25T00:50:00Z')   // 03:50 EEST
  assert.equal(local(2026, 9, 25, 3, 24, 0, 0, now).toISOString(), '2026-10-25T00:24:00.000Z')
})

test('an ordinary time is as it was', () => {
  const now = new Date('2026-10-25T10:00:00Z')
  assert.equal(stamp('2026-10-25 09:00 x', now).toISOString(), '2026-10-25T07:00:00.000Z')
})
