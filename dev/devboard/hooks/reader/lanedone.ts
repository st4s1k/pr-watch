// What each app lane put live, for its Done under its Queue (the maintainer, 2026-10-24: "done (forever until mark all
// as seen)"): the commits its own "pushed <sha> to main" lines name in queue.log, each live at the next release commit
// on main (the one tagged v…), so a tests fix that a features release cut counts under Tests. Newest first. Done holds
// every one since that lane's Mark all seen was last pressed (its doneSeen mark in state/lane-<lane>.json: its time, then
// the newest release the board showed then); never pressed, since midnight. A commit after the last release is not live yet: left out
// till then. Only the push lines queue.log still holds count: the reader reads its last 4 MiB, about five days.
import type { ToolsDone } from '../model.ts'
import { iso, isoSeconds, mdhm, midnight, plusMinutes, when } from './clock.ts'
import { out, splitLines, type Io } from './io.ts'
import { LANE_IDS, laneBy, RUNNERS, type RunnerState } from './lanetable.ts'
import { laneFile, markIn } from './lanestate.ts'
import type { Files } from './paths.ts'
import { PUSHED } from './shipping.ts'
import { withText } from './donetext.ts'
import { withSonar } from './sonarword.ts'
import { plain } from './text.ts'

export type AppLane = Exclude<RunnerState, 'tools'>
export type DoneLane = RunnerState
export const APP_LANES: AppLane[] = RUNNERS.filter((r) => r.id !== 'tools').map((r) => r.state as AppLane)   // the tools runner cuts no release

const RELEASE_TAG = /(^|, )tag: v\d/
const SHA = /^[0-9a-f]{7,40}$/

export type Live = { sha: string; title: string; at: Date; release: string }   // release: the commit it went live with

// The commits a lane's lines say it pushed to main, short as the lines write them
export const pushedShas = (lines: string[]) =>
  lines.flatMap((l) => PUSHED.exec(l)?.[1] ?? []).filter((s) => SHA.test(s))

// `git log --reverse` lines "<sha>\t<ISO time>\t<refs>\t<subject>", oldest first: each commit with the time of the
// next release commit (itself, when it is one); the ones after the last release left out
export function liveCommits(log: string): Live[] {
  const lines = splitLines(log).map((l) => l.split('\t'))
  const live: Live[] = []
  let at: Date | null = null
  let release = ''
  for (const [sha = '', time = '', refs = '', subject = ''] of lines.reverse()) {
    if (RELEASE_TAG.test(refs)) [at, release] = [iso(time), sha]
    if (at && sha) live.push({ sha, title: plain(subject), at, release })
  }
  return live.reverse()
}

// A doneSeen mark: "<ISO time> <release sha>"; the sha is missing in one from before it was kept
function pressOf(text: string | null) {
  const [time = '', release = ''] = (text ?? '').trim().split(/\s+/)
  return { at: iso(time), release }
}

// `release`: the newest release read, kept with a press: a release made before the press but pushed after it (a
// release commit is made a few minutes before its push) still counts as new
export type LaneDoneRead = { done: Record<AppLane, ToolsDone[]>; seen: Record<AppLane, string>; release: string }

// One git log for all three lanes, from an hour before the earliest of their presses (or midnight): a push made before
// it and released after is missed, accepted
export async function laneDone(io: Io, f: Files, lines: Record<AppLane, string[]>): Promise<LaneDoneRead> {
  const moved = (await io.read(f.at(LANE_IDS))) !== null   // the lane files are named by the ids
  const press = Object.fromEntries(await Promise.all(APP_LANES.map(async (lane) =>
    [lane, pressOf(markIn(await io.read(f.at(laneFile(lane, moved))), 'doneSeen'))] as const))) as Record<AppLane, ReturnType<typeof pressOf>>
  const day = midnight(io.now)
  const from = (lane: AppLane) => press[lane].at || day
  const earliest = new Date(Math.min(...APP_LANES.map((lane) => from(lane).getTime())))
  const log = await out(io, 'git', '-C', f.repo, 'log', '--first-parent', '--reverse', 'origin/main',
    '--since=' + isoSeconds(plusMinutes(earliest, -60)), '--format=%H%x09%cI%x09%D%x09%s')
  const live = liveCommits(log).reverse()                 // newest first
  const order = new Map([...live].reverse().map((c, i) => [c.release, i] as const))   // each release's place, oldest first
  const isNew = (lane: AppLane) => {
    const seen = order.get(press[lane].release)
    return seen == null ? (c: Live) => c.at >= from(lane) : (c: Live) => order.get(c.release)! > seen   // not in the log read: by time
  }
  const ofLane = (lane: AppLane): ToolsDone[] => {
    const shas = pushedShas(lines[lane])
    const fresh = isNew(lane)
    return live.filter((c) => fresh(c) && shas.some((s) => c.sha.startsWith(s)))
      .map((c) => ({ title: c.title, time: when(c.at, io.now), day: mdhm(c.at), sha: c.sha.slice(0, 7) }))
  }
  const each = <T>(of: (lane: AppLane) => T) => Object.fromEntries(APP_LANES.map((lane) => [lane, of(lane)])) as Record<AppLane, T>
  const at = (lane: AppLane) => press[lane].at
  const shown = each(ofLane)
  const done = Object.fromEntries(await Promise.all(APP_LANES.map(async (lane) =>
    [lane, await withText(io, f, laneBy('state', lane)!.folder!, await withSonar(io, f.repo, shown[lane]))] as const))) as Record<AppLane, ToolsDone[]>
  return { done, seen: each((lane) => (at(lane) ? when(at(lane)!, io.now) : '')), release: live[0]?.release ?? '' }
}
