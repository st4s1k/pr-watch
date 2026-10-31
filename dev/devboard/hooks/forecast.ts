// Where the 5-hour window and the week run out down the three queues (the maintainer, 2026-10-10: the queued items
// "that might not make it into the current claude session limits", "or just fading them", then "yes" to fading them
// under a dim line). Each item costs what builds of its size and kind cost (its `cost`, reader/expected.ts), once per
// part left; the one being built what it still needs: its cost less what it spent, and once past it a quarter of it
// more. The runners take their items in turn (the first of each queue, then the second of each, ...), the costs added
// up in that order against what is left of the window and of the week, in M units by usage.ts's calibration; a
// runner stopped, off or paused by you takes none (lists.ts). With the gate on, a line where builds pause (the calendar
// plus its points), saying when they go on: the calendar climbs, about 14 % a day, so an item under it waits hours, not
// the week (the maintainer, 2026-10-12: "really 10 items for the whole week?"). The gate looks before a build starts,
// so a build started under it runs to its end. Each item starts when the items before it in its own runner are built
// (their usual build time, the devboard's reader/queue.rs), and the line climbs meanwhile: an item is under it only when the use
// before it (what the items that start before it cost, in any runner) and its own build's cost no longer fit under the
// line at its start, as the runners' gate (gateroom.ts; the maintainer, 2026-10-13: "ok" to each item's expected
// start, its time when that item really starts, then "yes" to room for the next build). A second line where the week
// really runs out, as with the gate off. The pause line also says when builds start to wait, the Day view's time
// (dayview.ts waitOf; the maintainer, 2026-10-13: "y" to both times on it). In budget mode (budget.ts) the pause line is the builds' own: an item is under
// it when the builds' own use, what starts before it and its cost no longer fit under their line at its start. Pure, no $.
import { allowedAt, budgetGoOn } from './budget.ts'
import { waitOf, type Wait } from './dayview.ts'
import { buildsOf, calendarOf, gateOf, goOn, ownMode, pauseAt, usedOf } from './gate.ts'
import { fits, stillSpends } from './gateroom.ts'
import type { QueueKey } from './lists.ts'
import type { QueueItem, Usage } from './model.ts'
import { dayHm, hm, midnight } from './reader/clock.ts'
import { RUNNERS } from './reader/lanetable.ts'

// A line over the first item a limit does not reach (its place in its list), its words, what the items under it
// wait for: the window (dim) or the week (fainter), and whether it is where builds pause (gate: drawn yellow)
export type Cut = { at: number; words: string; faint: 'window' | 'week'; gate?: true; short?: string; pause?: true; preview?: true
  undo?: true }
// short: its words without when builds start to wait, for a card too narrow for both times; pause: your "pause here";
// preview: the one under the pointer; undo: the pointer on a pause here's ‖ (a click takes it away)
// A runner whose list was not handed in has no key (the board hands in every runner's)
export type Cuts = Record<QueueKey, Cut[]>
// room: what is left, M units, for an item that starts <start> minutes from now (the pause line climbs, the window's
// and the week's end stay); gate: what it stops is a build's start (the gate), not a build midway (the window, the
// week's end); words: the line's over an item that starts then with <before> M units used before it; short: those
// without when builds start to wait
type Words = (before: number, start?: number) => string
type Limit = { room: (start: number) => number; words: Words; short?: Words; faint: Cut['faint']; gate?: boolean }
// An item's turn: its runner and place, the M units used before it and after it in turn, when it starts (minutes from
// now), what its next build costs, and what the items that start before it cost, in any runner (`begun`, the use the
// gate sees then)
type Turn = { lane: QueueKey; at: number; before: number; after: number; start: number; cost: number; building: boolean; begun: number }
// One build in the order the gate sees them: when it starts (minutes from now), what it spends, whether it is in
// flight, and the turn it opens (an item's first build; the parts after it open none)
type Spend = { start: number; units: number; building: boolean; turn?: Turn }

const TURNS = RUNNERS.map((r) => r.state) as QueueKey[]   // the runners, in the order their turns are counted
const NONE = (lanes: QueueKey[]) => Object.fromEntries(lanes.map((l) => [l, []])) as unknown as Cuts

// What an item still costs, M units: a waiting one its cost for each part left; the one being built what it still
// spends (gateroom.ts), and the parts after it
export function need(i: QueueItem) {
  const cost = i.cost || 0
  return (i.building ? stillSpends(i) : cost) + (partsLeft(i) - 1) * cost
}

// How long an item still takes to build, minutes: a waiting one its usual time for each part left; the one being built
// its time left (none once past it), and the parts after it
export function takes(i: QueueItem) {
  const minutes = i.minutes || 0
  return (i.building ? Math.max(0, minutes - (i.ran || 0)) : minutes) + (partsLeft(i) - 1) * minutes
}

// How many builds an item still needs: one, or one for each part left
const partsLeft = (i: QueueItem) => (i.parts ? Math.max(1, i.parts.total - i.parts.shipped) : 1)

// Each build an item still needs, from <start>: the first (the one being built: what it still spends), then each part
// after it once the one before is built
function spends(i: QueueItem, start: number, turn: Turn): Spend[] {
  const cost = i.cost || 0
  const minutes = i.minutes || 0
  const first = i.building ? Math.max(0, minutes - (i.ran || 0)) : minutes
  return [{ start, units: i.building ? stillSpends(i) : cost, building: i.building, turn },
    ...Array.from({ length: partsLeft(i) - 1 }, (_, k) => ({ start: start + first + k * minutes, units: cost, building: false }))]
}

// "Mon 12 08:00" as "Mon 08:00"
const day = (resets: string) => resets.replace(/^(\w+) \d+ /, '$1 ')

// What is left of the window, to the pause (gate on) and of the week, M units, and the words of each one's line, in
// that order; none for one not calibrated
export function limits(u: Usage | null | undefined): Limit[] {
  if (!u) return []
  const found: Limit[] = []
  if (u.window_unit) {
    const left = Math.max(0, Math.round(100 - u.window))
    const resets = /^\d\d:\d\d$/.test(u.window_resets) ? 'window resets ' + u.window_resets : 'the window runs out here'   // "none open"
    found.push(steady((100 - u.window) * u.window_unit, 'window', () => resets + ' · ≈ ' + left + ' % left'))
  }
  if (u.week_unit) {
    const unit = u.week_unit
    const used = usedOf(u)                                 // the week as the gate reads it, with its tenths
    const g = gateOf({ ...u, calendar: calendarOf(u) })   // the exact calendar, as usage.ts's gate looks
    if (ownMode(u)) {
      if (g.on && !u.gate_free) found.push(budgetLimit(u, unit))
    } else if (g.pauses && g.pause! < 100) {
      const room = (start: number) => {
        const pause = pauseAt(u, start)
        return pause === null ? Infinity : (pause - used) * unit     // the week's last 12 h: no pause
      }
      const wait = u.series ? waitOf(u.series, u) : null
      const words = (before: number, start = 0) => paused(u, used + before / unit, start, wait)
      const short = wait?.at != null ? (before: number, start = 0) => paused(u, used + before / unit, start, null) : undefined
      found.push({ room, faint: 'week', gate: true, words, ...(short ? { short } : {}) })
    }
    const resets = u.week_resets ? ' · resets ' + day(u.week_resets) : ''
    found.push(steady((100 - used) * unit, 'week', () => 'the week runs out here' + resets))
  }
  return found
}

// Budget mode: the builds' room under their own line (budget.ts) for an item that starts <start> minutes from now, from
// their own use; the line's words say when their line reaches the builds before it and its own
function budgetLimit(u: Usage, unit: number): Limit {
  const own = buildsOf(u)
  const room = (start: number) => {
    const line = allowedAt(u, start)
    return line === null ? Infinity : (line - own) * unit     // the week's last 12 h: no pause
  }
  const words = (before: number, start = 0) => {
    const at = budgetGoOn(u, own + before / unit, start)
    return 'builds pause here' + (at ? ' · go on ≈ ' + dayHm(at) : u.gate_opens ? ' · no pause from ' + u.gate_opens : '')
  }
  return { room, faint: 'week', gate: true, words }
}

// A limit whose room stays the same whenever an item starts: the window's, the week's end
const steady = (left: number, faint: Cut['faint'], words: () => string): Limit => ({ room: () => left, faint, words })

// The pause line's words over an item that starts <start> minutes from now with <used> % of the week used: when builds
// start to wait (`wait`, the Day view's time: "builds pause here from ≈ 02:15", its day when not today; "builds wait
// now" while they wait; left out when the zig-zag does not meet the line, or meets it only after they go on), then
// when they go on, never before that start, or "no pause from Sun 20:00" when the week's last 12 h come first (or no
// pace line was read)
function paused(u: Usage, used: number, start: number, wait: Wait | null) {
  const at = goOn(u, used, start)
  const from = wait?.at != null && (!at || wait.at < at.getTime()) ? ' from ≈ ' + today(wait.at, wait.now) : ''
  return (wait?.over ? 'builds wait now' : 'builds pause here' + from) +
    (at ? ' · go on ≈ ' + dayHm(at) : u.gate_opens ? ' · no pause from ' + u.gate_opens : '')
}

// A time to come: "02:15" today, "Wed 02:15" another day
const today = (at: number, now: number) =>
  (midnight(new Date(at)).getTime() === midnight(new Date(now)).getTime() ? hm : dayHm)(new Date(at))

// Each queue's lines: the window's over the first item it does not reach, the pause's over the first whose build
// does not fit under it (the line where it is at that item's start), the week's over the first the week does not
// reach; a line left out when a later one of these comes first or on the same item. None when everything fits, or
// with no cost known
export function cuts(lists: Partial<Record<QueueKey, QueueItem[]>>, u: Usage | null | undefined): Cuts {
  const lanes = TURNS.filter((l) => lists[l])
  const found = NONE(lanes)
  const turns: Turn[] = []
  const builds: Spend[] = []
  const most = Math.max(...lanes.map((l) => lists[l]!.length))
  const clock = Object.fromEntries(TURNS.map((l) => [l, 0])) as Record<QueueKey, number>   // when each runner's next item starts
  let sum = 0
  for (let at = 0; at < most; at++) {
    for (const lane of lanes) {
      const i = lists[lane]![at]
      if (!i) continue
      const turn = { lane, at, before: sum, after: (sum += need(i)), start: clock[lane], cost: i.cost || 0, building: i.building, begun: 0 }
      turns.push(turn)
      builds.push(...spends(i, clock[lane], turn))
      clock[lane] += takes(i)
    }
  }
  if (!sum) return found
  begunBefore(builds)
  for (const limit of limits(u)) {
    const stops = (t: Turn) => (limit.gate ? !t.building && !fits(t.begun, t.cost, limit.room(t.start)) : t.after > limit.room(t.start))
    for (const lane of TURNS) {
      const first = turns.find((t) => t.lane === lane && stops(t))
      if (!first) continue
      const before = limit.gate ? first.begun + first.cost : first.before
      const line: Cut = { at: first.at, words: limit.words(before, first.start), faint: limit.faint }
      const short = limit.short?.(before, first.start)
      found[lane].push(limit.gate ? { ...line, gate: true, ...(short && short !== line.words ? { short } : {}) } : line)
    }
  }
  for (const lane of lanes) found[lane] = found[lane].filter((c, n, all) => !all.slice(n + 1).some((later) => later.at <= c.at))
  return found
}

// Each turn's `begun`: what the builds that start before it cost, in any runner, each part of an item at its own
// start, as the gate counts them: by start, the builds in flight first, then in turn (with no build time known, all
// start now)
function begunBefore(builds: Spend[]) {
  let used = 0
  for (const b of [...builds].sort((x, y) => x.start - y.start || Number(y.building) - Number(x.building))) {
    if (b.turn) b.turn.begun = used
    used += b.units
  }
}

// How faint the item at <at> is: under the week's line, the window's, or neither
export function faintAt(lines: Cut[], at: number): Cut['faint'] | null {
  const over = lines.filter((c) => c.at <= at && !c.preview)            // a pause here not placed yet fades nothing
  return over.length ? over[over.length - 1]!.faint : null
}
