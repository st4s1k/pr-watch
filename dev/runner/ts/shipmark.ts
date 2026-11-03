// An item leaves the queue when it ships (the maintainer, 2026-10-26, from a review of the queue folder): its title is
// recorded when its ship starts (state/shipping-<lane>.json), so a doctor's push and a watchdog restart mark the right
// item, not one found by the commit subject. A mark that fails is said in queue.log and tried again at the next ship.
// Pure: the world keeps the record (shipworld.mjs).

// The item(s) in flight, the commit and its subject (a rebase keeps the subject), and whether it is on main
export type Flight = { titles: string[]; sha: string; subject: string; pushed: boolean }

export type MarkWorld = {
  say(line: string): void
  subject(sha: string): string
  queueDone?(title: string, sha: string): void | string   // a why when the mark failed and may work later
  flight?(): Flight | null
  setFlight?(record: Flight | null): void
  itemText?(title: string): string | null   // the item's file in the queue now; null when it is gone or parked
  itemDone?(title: string, sha: string): boolean   // the item is in done/ with this commit (its sha, or its change is on main)
  parkedSlug?(title: string): string | null // the slug of the parked item whose whole title is <title>; null: not parked
}

// Each title marked done; a failed one is said and kept in the record, so the next ship tries it again
export function markShipped(w: MarkWorld, titles: string[], sha: string) {
  const left = titles.filter((title) => {
    const why = w.queueDone?.(title, sha)
    if (typeof why !== 'string' || !why) return false
    w.say(`  could not mark ${title} done: ${why}`)
    return true
  })
  const record = recordOf(w, sha)                   // another item's record (a doctor's push) stays as it is
  if (record) w.setFlight?.(left.length ? { ...record, titles: left, sha, pushed: true } : null)
}

// What an earlier ship left: items on main still queued
export function settleLeft(w: MarkWorld) {
  const record = w.flight?.()
  if (record?.pushed) markShipped(w, record.titles, record.sha)
}

// The record, when it is for <sha>: the same commit, or one with its subject (a rebase or a fix keeps it)
function recordOf(w: MarkWorld, sha: string) {
  const record = w.flight?.()
  return record && (record.sha === sha || (record.subject !== '' && record.subject === w.subject(sha))) ? record : null
}

// The title a ship goes by: the one given, else the recorded one when it is for this commit; '' when neither
export function titleFor(w: MarkWorld, sha: string, given: string) {
  const record = recordOf(w, sha)
  return given || (record && !record.pushed ? record.titles[0] ?? '' : '')
}

// A ship begins: its item is in flight
export const noteShip = (w: MarkWorld, sha: string, title: string) =>
  w.setFlight?.({ titles: [title || w.subject(sha)], sha, subject: w.subject(sha), pushed: false })

// <sha> landed on main (before the release, which takes minutes): its item is on main
export function notePushed(w: MarkWorld, sha: string) {
  const record = recordOf(w, sha)
  if (record) w.setFlight?.({ ...record, sha, pushed: true })
}

// A doctor's push landed <sha>: the item in flight for it (else the commit's subject) leaves the queue
export const markPushed = (w: MarkWorld, sha: string) => markShipped(w, recordOf(w, sha)?.titles ?? [w.subject(sha)], sha)

// A doctor's push for any lane: the world (one per queue folder) whose record is for <sha>, else whose queue holds the
// commit's subject, marks it; none: the first (the runner's own)
export function markPushedIn(worlds: MarkWorld[], sha: string) {
  const own = worlds.find((w) => recordOf(w, sha)) ?? worlds.find((w) => w.itemText?.(w.subject(sha)) != null) ?? worlds[0]!
  markPushed(own, sha)
}

// The item's text as the ship began (null: not asked, or no such item)
export const itemSeen = (w: MarkWorld, title: string) => (title ? w.itemText?.(title) ?? null : null)

// The item was parked, dropped or edited since <seen>: said, and the ship pushes nothing (the maintainer, 2026-10-26,
// on a paused ship: "Finish it before it ships")
export function itemChanged(w: MarkWorld, sha: string, title: string, seen: string | null) {
  if (seen === null || w.itemText?.(title) === seen) return false
  w.say(`  ${sha.slice(0, 7)} not pushed: its item changed since the build began`)
  return true
}

// Its item ended while the ship waited for a fix session (a Pause held one wait 4.5 h on 2026-11-02, after a second ship
// had put the commit on main): 'shipped' when the item is in done/ with this commit, 'held' when it was queued at the
// start and is parked or gone now; null: it is still there
export function itemEnded(w: MarkWorld, sha: string, title: string, seen: string | null): 'shipped' | 'held' | null {
  if (!title) return null
  if (w.itemDone?.(title, sha)) return 'shipped'
  return seen !== null && w.itemText?.(title) == null ? 'held' : null
}
