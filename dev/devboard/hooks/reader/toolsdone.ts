// What the tools runner delivered (the maintainer, 2026-10-12: "I don't see what was delivered by the dev tool
// runner"): the `queue` branch's "done: <title> (<sha>)" commits, made as an item goes to dev/queue/done/tools/ after
// its merge, and "part: <title> (<sha>)" for a part built. Each at its commit's time: when it merged, and so went live
// (the board reloads by itself); newest first, as git gives them. One that still waits for the runners' restart to go live
// is left out till then. Done holds every one since Mark all seen was last pressed (the maintainer, 2026-10-21: "can
// we have this not time erased, but a button"), its time kept in the tools' lane file (state/lane-tools.json); never pressed, since midnight.
import type { ToolsDone } from '../model.ts'
import { iso, isoSeconds, mdhm, midnight, when } from './clock.ts'
import { out, splitLines, type Io } from './io.ts'
import { laneFile, markIn } from './lanestate.ts'
import type { Files } from './paths.ts'
import { withText } from './donetext.ts'
import { withSonar } from './sonarword.ts'
import { plain } from './text.ts'

const DONE = /^(?:done|part): (.+) \(([0-9a-f]{7,40})\)$/    // on the `queue` branch: an item done, or a part of one built

// `done`: the new ones; `last`: the newest today, seen or not (Last done); `seen`: when it was pressed ("11:42",
// "yesterday 11:42"), '' never
export type DoneRead = { done: ToolsDone[]; last?: ToolsDone; seen: string }

type Dated = ToolsDone & { at: Date }

// The items in `git log`'s lines "<ISO time>\t<subject>" from `since` on, each its time said from `now`
function dated(log: string, since: Date, now: Date): Dated[] {
  return splitLines(log).flatMap((line) => {
    const [time = '', subject = ''] = line.split('\t')
    const at = iso(time)
    const m = DONE.exec(subject)
    return at && m && at >= since ? [{ title: plain(m[1]!), time: when(at, now), day: mdhm(at), sha: m[2]!, at }] : []
  })
}

export const doneSince = (log: string, since: Date, now: Date): ToolsDone[] =>
  dated(log, since, now).map(({ title, time, sha }) => ({ title, time, sha }))

// Read from the `queue` branch as GitHub has it (origin/queue) and as the clone has it, each sha once, from the earlier
// of the press and midnight; `waits`: the item in flight that waits to go live (its title, or how it starts), none when none waits
export async function toolsDone(io: Io, f: Files, waits = ''): Promise<DoneRead> {
  const pressed = iso(markIn(await io.read(f.at(laneFile('tools'))), 'doneSeen').trim())   // when Mark all seen was last pressed
  const day = midnight(io.now)
  const from = pressed && pressed < day ? pressed : day
  const log = await out(io, 'git', '-C', io.tools, 'log', '--branches=queue', '--remotes=origin/queue',
    '--since=' + isoSeconds(from), '--format=%cI%x09%s', '--', ':(top)done/tools', ':(top)tools')   // the tools lane's files only
  const merged = dated(log, from, io.now)
  const all = merged.filter((x, i) => merged.findIndex((y) => y.sha === x.sha) === i)       // each sha once
    .sort((a, b) => b.at.getTime() - a.at.getTime())
    .filter((x) => !waits || !x.title.startsWith(waits))
  const bare = ({ title, time, day, sha }: Dated): ToolsDone => ({ title, time, day, sha })
  const today = all.find((x) => x.at >= day)
  const done = await withText(io, f, 'tools', await withSonar(io, io.tools, all.filter((x) => x.at >= (pressed || day)).map(bare)))
  return { done, ...(today ? { last: bare(today) } : {}),
    seen: pressed ? when(pressed, io.now) : '' }
}
