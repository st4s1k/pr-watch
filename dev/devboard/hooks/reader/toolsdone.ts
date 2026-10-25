// What the tools runner delivered (the maintainer, 2026-10-12: "I don't see what was delivered by the dev tool
// runner"): the tools' main's own "work.md: <title> done (<sha>)" commits, made as an item goes under work.md's Done
// after its merge, so one merged by hand counts too. Each at its commit's time: when it merged, and so went live (the
// board reloads by itself); newest first, as git gives them. One that still waits for the runners' restart to go live
// is left out till then. Done holds every one since Mark all seen was last pressed (the maintainer, 2026-10-21: "can
// we have this not time erased, but a button"), its time kept in state/.tools-done-seen; never pressed, since midnight.
import type { ToolsDone } from '../model.ts'
import { iso, isoSeconds, mdhm, midnight, when } from './clock.ts'
import { out, splitLines, type Io } from './io.ts'
import type { Files } from './paths.ts'
import { withSonar } from './sonarword.ts'
import { plain } from './text.ts'

const DONE = /^work\.md: (.+) done \(([0-9a-f]{7,40})\)$/
const QUEUE_DONE = /^done: (.+) \(([0-9a-f]{7,40})\)$/    // on the `queue` branch, since the queue became a folder
export const SEEN = '.tools-done-seen'           // in state/: when Mark all seen was last pressed, an ISO time

// `done`: the new ones; `last`: the newest today, seen or not (Last done); `seen`: when it was pressed ("11:42",
// "yesterday 11:42"), '' never
export type DoneRead = { done: ToolsDone[]; last?: ToolsDone; seen: string }

type Dated = ToolsDone & { at: Date }

// The items in `git log`'s lines "<ISO time>\t<subject>" from `since` on, each its time said from `now`
function dated(log: string, since: Date, now: Date, re = DONE): Dated[] {
  return splitLines(log).flatMap((line) => {
    const [time = '', subject = ''] = line.split('\t')
    const at = iso(time)
    const m = re.exec(subject)
    return at && m && at >= since ? [{ title: plain(m[1]!), time: when(at, now), day: mdhm(at), sha: m[2]!, at }] : []
  })
}

export const doneSince = (log: string, since: Date, now: Date): ToolsDone[] =>
  dated(log, since, now).map(({ title, time, sha }) => ({ title, time, sha }))

// Read from main as GitHub has it (origin/main) and as the clone has it, and the `queue` branch's "done:" commits
// the same way, each sha once, from the earlier of the press and midnight; `waits`: the item in flight that waits to go live (its title, or how it starts), none when none waits
export async function toolsDone(io: Io, f: Files, waits = ''): Promise<DoneRead> {
  const pressed = iso(((await io.read(f.at(SEEN))) ?? '').trim())
  const day = midnight(io.now)
  const from = pressed && pressed < day ? pressed : day
  const log = await out(io, 'git', '-C', io.tools, 'log', '--branches=main', '--remotes=origin/main',
    '--since=' + isoSeconds(from), '--format=%cI%x09%s')
  const queued = await out(io, 'git', '-C', io.tools, 'log', '--branches=queue', '--remotes=origin/queue',
    '--since=' + isoSeconds(from), '--format=%cI%x09%s')
  const merged = [...dated(log, from, io.now), ...dated(queued, from, io.now, QUEUE_DONE)]
  const all = merged.filter((x, i) => merged.findIndex((y) => y.sha === x.sha) === i)       // each sha once
    .sort((a, b) => b.at.getTime() - a.at.getTime())
    .filter((x) => !waits || !x.title.startsWith(waits))
  const bare = ({ title, time, day, sha }: Dated): ToolsDone => ({ title, time, day, sha })
  const today = all.find((x) => x.at >= day)
  const done = await withSonar(io, io.tools, all.filter((x) => x.at >= (pressed || day)).map(bare))
  return { done, ...(today ? { last: bare(today) } : {}),
    seen: pressed ? when(pressed, io.now) : '' }
}
