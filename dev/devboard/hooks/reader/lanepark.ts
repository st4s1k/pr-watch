// What each lane's Parked part lists (the maintainer, 2026-10-24: "parked (with un park on hover, and park on hover from
// queue somehow)"). Every lane's parks and cuts are files in dev/queue/parked/<lane>/ ("Parked: <time> · <why>" last,
// "cut: <why>" for a cut item, runner/ts/queuedir.mjs). Newest first. Pure but for the reads.
import { mdhm, iso } from './clock.ts'
import type { Io } from './io.ts'
import type { Files } from './paths.ts'
import type { AppLane } from './lanedone.ts'
import { plain } from './text.ts'

export type ParkLane = AppLane | 'tools'
// day: "10-24 09:12"; file: where its text is, none when it cannot be put back
export type ParkedRow = { title: string; day: string; why: string; file?: string }
export type ParkRows = Partial<Record<ParkLane, ParkedRow[]>>

// A parked file as a row: its title, its time and why from its last line
export function folderRow(file: string, text: string): ParkedRow | null {
  const m = /\nParked: (\d{4}-\d\d-\d\d \d\d:\d\d) · ([^\n]*)\s*$/.exec(text)
  const at = m ? iso(m[1]!) : null
  const title = /^\*\*(.+?)\*\*/.exec(text.trim())?.[1]
  return m && at && title ? { title: plain(title), day: mdhm(at), why: m[2]!.trim(), file } : null
}

// A lane's folder under dev/queue/parked/
const FOLDERS: Record<ParkLane, string> = { queue: 'app', bugs: 'bugs', testfix: 'tests', tools: 'tools' }

const newest = (rows: ParkedRow[]) => [...rows].sort((a, b) => Number(a.day < b.day) - Number(a.day > b.day))

// Each lane's parked rows from the files of its folder; <queued>: the titles in the three app queues (a row whose item
// is queued again is a half-done Unpark: left out)
export async function lanePark(io: Io, f: Files, queued: string[]): Promise<ParkRows> {
  const back = new Set(queued.map((t) => plain(t)))
  const rows: Record<ParkLane, ParkedRow[]> = { queue: [], bugs: [], testfix: [], tools: [] }
  for (const lane of Object.keys(FOLDERS) as ParkLane[]) {
    const folder = f.queue + '/parked/' + FOLDERS[lane]
    const files = (await io.list(folder)).map((e) => e.name).filter((n) => n.endsWith('.item') && !n.startsWith('.'))
    for (const name of files) {
      const row = folderRow(folder + '/' + name, (await io.read(folder + '/' + name)) ?? '')
      if (row && !(lane !== 'tools' && back.has(row.title))) rows[lane].push(row)
    }
    rows[lane] = newest(rows[lane])
  }
  return rows
}
