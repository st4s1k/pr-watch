// The Build row's times of the item handed to its check: its build session's READY line and the start before it, both
// in its own lane. Its own READY names its commit; else it is the last READY before its check whose commit has the same
// subject (the runner moves the commit onto main before the check; a fix session's commit keeps the build's subject).
// None (an item shipped by hand, its session cut off): no times, never an older build's (the maintainer's card,
// 2026-10-15: "Build 216 min · 03:19 – 06:55", the times of a build from the night before).
import { stamp } from './clock.ts'
import { out, type Io } from './io.ts'
import { lastIndex, otherLane, startItem } from './lanes.ts'
import { filesOf } from './paths.ts'
import { after, title } from './text.ts'

const READY = 'build session: READY '

export type BuildSpan = { item: string | null; from: Date | null; to: Date | null }

// <sha>: the commit checked, its line at <at>; <its>: its title, from its subject
export async function buildSpan(io: Io, log: string[], sha: string, at: number, its: string): Promise<BuildSpan> {
  const ready = await ownReady(io, log, sha, at, its)
  const began = ready < 0 ? -1 : lastIndex(log, (l) => !otherLane(l) && l.includes(' start: '), ready)
  return { item: began < 0 ? null : startItem(log[began]!), from: began < 0 ? null : stamp(log[began]!),
    to: ready < 0 ? null : stamp(log[ready]!) }
}

// The line of its own READY, -1 for none
async function ownReady(io: Io, log: string[], sha: string, at: number, its: string) {
  const own = lastIndex(log, (l) => !otherLane(l) && l.includes(READY + sha))
  if (own >= 0 || !its) return own
  const last = lastIndex(log, (l) => !otherLane(l) && l.includes(READY), at + 1)
  if (last < 0) return -1
  const commit = after(log[last]!, READY).split(' ')[0]!
  const subject = await out(io, 'git', '-C', filesOf(io).repo, 'log', '-1', '--format=%s', commit)
  return title(subject) === its ? last : -1
}
