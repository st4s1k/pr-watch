// What the tools runner delivered today (the maintainer, 2026-10-12: "I don't see what was delivered by the dev tool
// runner"): the tools' main's own "work.md: <title> done (<sha>)" commits, made as an item goes under work.md's Done
// after its merge, so one merged by hand counts too. Each at its commit's time: when it merged, and so went live (the
// board reloads by itself); newest first, as git gives them. One that still waits for the runners' restart to go live
// is left out till then.
import type { ToolsDone } from '../model.ts'
import { hm, iso, isoSeconds, midnight, ymd } from './clock.ts'
import { out, splitLines, type Io } from './io.ts'
import { plain } from './text.ts'

const DONE = /^work\.md: (.+) done \(([0-9a-f]{7,40})\)$/

// The items done on `now`'s day, from `git log`'s lines "<ISO time>\t<subject>"
export function doneToday(log: string, now: Date): ToolsDone[] {
  return splitLines(log).flatMap((line) => {
    const [time = '', subject = ''] = line.split('\t')
    const at = iso(time)
    const m = DONE.exec(subject)
    return at && m && ymd(at) === ymd(now) ? [{ title: plain(m[1]!), time: hm(at), sha: m[2]! }] : []
  })
}

// Today's, read from main as GitHub has it (origin/main) and as the clone has it, each once; `waits`: the item in
// flight that waits to go live (its title, or how it starts), none when none waits
export async function toolsDone(io: Io, waits = ''): Promise<ToolsDone[]> {
  const log = await out(io, 'git', '-C', io.tools, 'log', '--branches=main', '--remotes=origin/main',
    '--since=' + isoSeconds(midnight(io.now)), '--format=%cI%x09%s')
  return doneToday(log, io.now).filter((x) => !waits || !x.title.startsWith(waits))
}
