// What went wrong in a lane, from its own lines in queue.log and its processes (the maintainer, 2026-10-08: "fixing is
// your responsibility, or rather orchestrators responisiblity"): a release that failed. A stop that is not the
// maintainer's and a stage or session stuck are devboard/hooks/reader/lanehang.ts's, which the board reads too. Pure:
// what the watchdog sees comes in as a Look.
import { said, type Look } from '../../devboard/hooks/reader/lanehang.ts'

const RELEASE = /^  release (v\S+) failed/

// The first release that failed in <lines> from line <from> on: its number, its line and its version
export function releaseIn(lines: string[], from: number): { n: number; line: string; version: string } | null {
  for (let i = from; i < lines.length; i++) {
    const m = RELEASE.exec(said(lines[i]!))
    if (m) return { n: i, line: lines[i]!, version: m[1]! }
  }
  return null
}

// The processes of the lane, for the doctor: pid, how long it runs, its command's start
export const procsOf = (k: Look) => k.table.filter((p) => k.tree.has(p.pid))
  .map((p) => `${p.pid} · ${Math.floor(p.secs / 60)} min · ${p.command.split('\n')[0]!.slice(0, 160)}`).slice(0, 30)
