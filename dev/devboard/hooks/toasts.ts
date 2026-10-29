// What deserves a toast, each with the key it is told once by, and the tone its notification is shown in. Pure, no $.
import type { BoardData, Tone } from './model.ts'
import { partKey } from './reader/parts.ts'
import { cut, plural, shortTest } from './text.ts'

// `quiet`: not said on a session's first read (a release that shipped before it)
export type Toast = { key: string; text: string; quiet?: boolean }
// A board's or the tools' release is told while this fresh, in minutes: an older one is no news (the board's first read of
// the day, a session opened later)
const FRESH = 15
// A toast kept as a notification until dismissed, with when it was said
export type Note = { key: string; text: string; at: number }

// Only news: a failed test, a release, a tests job run that failed, a costly build, a system the daily run of the three
// systems found red (the maintainer, 2026-10-29: "I wanna see as much progress as possible on mac first": told, not
// queued as a fix). A runner's red error (a stop, an inbox file not applied, a Stuck row) is an Errors row instead,
// sorted by the errors loop (runner/ts/runnererrors.ts; the maintainer, 2026-10-26: "Errors, sorted, and I'm told")
export function toasts(d: BoardData): Toast[] {
  const out: Toast[] = []
  for (const f of [...((d.testing && d.testing.failed) || []), ...(d.failing || [])]) {
    out.push({ key: 'failed:' + f.test, text: 'Test failed: ' + shortTest(f.test) + ': ' + cut(f.error, 80) })
  }
  const rel = (d.releases || []).find((r) => !r.kind)                // PR Watch's newest release
  if (rel) out.push({ key: 'release:' + rel.tag, quiet: true, text: 'Released ' + rel.tag + ': ' + rel.titles.join('; ') })
  for (const r of (d.releases || []).filter((x) => x.kind && x.minutes != null && x.minutes <= FRESH)) {   // each board's, while fresh
    out.push({ key: 'release:' + (r.sha || r.tag), quiet: true, text: r.tag + ': ' + r.titles.join('; ') })
  }
  const j = d.tests_job
  if (j && j.result === 'failed') {
    const names = j.failed.slice(0, 2).map((f) => shortTest(f.test)).join(', ') + (j.failed.length > 2 ? ' and ' + (j.failed.length - 2) + ' more' : '')
    const inQueue = j.failed.filter((f) => f.queued || f.already).length
    out.push({ key: 'tests-failed:' + j.tag,
      text: 'Tests failed on ' + j.tag + (names ? ': ' + names : '') + (inQueue ? ' · ' + plural(inQueue, 'bug item') + ' queued' : '') })
  }
  // A build at twice its usual cost, once per item, or per part of an item built in parts (the maintainer: "yes" to a
  // toast for it, after one cost 29.9 M against a usual 5.4 M and nobody saw it until it was done); the item's title
  // whole (the Notifications card wraps it: the maintainer, 2026-10-13: "can't see what's written when lines are long")
  const runners = [['', d.flight], ['Bug runner: ', d.bugs && d.bugs.flight]] as const
  for (const [who, f] of runners) {
    const usual = f?.usual
    if (f && f.item && f.units && usual && f.units >= 2 * usual) {
      out.push({ key: 'costly:' + partKey(f.item), text: who + f.item + ' has cost ' + f.units.toFixed(1) + ' M, twice a usual build (' + usual.toFixed(1) + ' M)' })
    }
  }
  for (const s of d.systems ?? []) {
    out.push({ key: 'systems:' + s.system + ':' + s.sha, text: s.system + ' fails on ' + s.sha + ' in the daily run of the three systems' })
  }
  return out
}

// The toasts not told yet in this session; on its first read, the quiet ones are noted without a toast
export function fresh(d: BoardData, said: string[]) {
  const first = !said.includes('baseline')
  const all = toasts(d).filter((n) => !said.includes(n.key))
  return { all, shown: all.filter((n) => !(first && n.quiet)), first }
}

// A notification's colour by its kind: stops, failures and an inbox file not applied red, a costly build, Stuck and a
// red system amber, a release green
export function noteTone(key: string): Tone {
  if (/^(stopped|bugs-stopped|failed|tests-failed|not-queued):/.test(key)) return 'error'
  if (/^(costly|stuck|systems):/.test(key)) return 'warning'
  if (/^release:/.test(key)) return 'success'
  return 'permission'
}
