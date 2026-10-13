// The flaky tests of the last 7 days (state/flaky.log: "2026-10-04 22:25 6a23dd5 test_pages.Pages.test_x" a line),
// each test once with its last line, the newest last. Older lines stay in the file and are not counted (the
// maintainer, 2026-10-13, of a "Flaky 5" whose tests had not failed since 10-06: "I wonder what these are").
import type { Flaky } from '../model.ts'
import { stamp } from './clock.ts'
import { splitLines } from './io.ts'

export function recentFlaky(text: string, now: Date): Flaky[] {
  // 7 days back on the calendar, so a clock change in between moves nothing
  const since = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 7, now.getHours(), now.getMinutes())
  const byTest = new Map<string, Flaky>()
  for (const line of splitLines(text)) {
    const p = line.trim().split(/\s+/)
    const at = stamp(line.trim())
    if (p.length < 4 || !at || at < since) continue          // too old, or not a line of the log
    const test = p.slice(3).join(' ')
    byTest.delete(test)                                       // its last line counts, at its place
    byTest.set(test, { time: p[0] + ' ' + p[1], commit: p[2]!, test })
  }
  return [...byTest.values()]
}
