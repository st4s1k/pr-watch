// What each lane's Parked part lists (the maintainer, 2026-10-24: "parked (with un park on hover, and park on hover from
// queue somehow)"). Every lane's parks and cuts are files in dev/queue/parked/<lane>/ ("Parked: <time> · <why>" last,
// "cut: <why>" for a cut item, runner/ts/queuedir.mjs), or a pair's JSON with its parked or cut field. Newest first.
// Pure but for the reads.
import { mdhm, iso } from './clock.ts'
import type { Io } from './io.ts'
import type { Files } from './paths.ts'
import { RUNNERS, type RunnerState } from './lanetable.ts'
import { folderFiles } from './queuefolder.ts'
import { waitLabel } from './parkwait.ts'
import { plain } from './text.ts'

export type ParkLane = RunnerState
// day: "10-24 09:12"; file: where its text is, none when it cannot be put back
export type ParkedRow = { title: string; day: string; why: string; file?: string; md?: string }
export type ParkRows = Partial<Record<ParkLane, ParkedRow[]>>

// A parked file as a row: its title, its time and why from its last line, its .md when it has one
export function folderRow(file: string, text: string, md = ''): ParkedRow | null {
  const m = /\nParked: (\d{4}-\d\d-\d\d \d\d:\d\d) · ([^\n]*)\s*$/.exec(text)
  const at = m ? iso(m[1]!) : null
  const title = /^\*\*(.+?)\*\*/.exec(text.trim())?.[1]
  const waits = waitLabel([...text.matchAll(/^Waits: (.+)$/gm)].map((w) => w[1]!.trim()))   // what it waits for, or why it can't be checked
  return m && at && title ? { title: plain(title), day: mdhm(at), why: waits ? `${m[2]!.trim()} · ${waits}` : m[2]!.trim(), file, ...(md ? { md } : {}) } : null
}

// A lane's folder under dev/queue/parked/
const FOLDERS = Object.fromEntries(RUNNERS.map((r) => [r.state, r.folder])) as Record<ParkLane, string>

const newest = (rows: ParkedRow[]) => [...rows].sort((a, b) => Number(a.day < b.day) - Number(a.day > b.day))

// Each lane's parked rows from the files of its folder; <queued>: the titles in the three app queues (a row whose item
// is queued again is a half-done Unpark: left out)
export async function lanePark(io: Io, f: Files, queued: string[]): Promise<ParkRows> {
  const back = new Set(queued.map((t) => plain(t)))
  const rows = Object.fromEntries(RUNNERS.map((r) => [r.state, []])) as unknown as Record<ParkLane, ParkedRow[]>
  for (const lane of Object.keys(FOLDERS) as ParkLane[]) {
    const sub = 'parked/' + FOLDERS[lane]
    for (const { file, text, md } of await folderFiles(io, f, sub)) {
      const row = folderRow(f.queue + '/' + sub + '/' + file, text, md)
      if (row && !(lane !== 'tools' && back.has(row.title))) rows[lane].push(row)
    }
    rows[lane] = newest(rows[lane])
  }
  return rows
}

// A later item as the window's Later table lists it: its title, when it was queued, why it is kept (its Valuable line),
// and the id `queuedir queue-it` takes
export type LaterRow = { title: string; day: string; valuable: string; id: string; md?: string }
export type LaterRows = Partial<Record<ParkLane, LaterRow[]>>

// Each lane's later items, from dev/queue/later/<lane>/ (the maintainer, 2026-10-27: a valuable cut item kept there),
// newest first
export async function laneLater(io: Io, f: Files): Promise<LaterRows> {
  const rows = Object.fromEntries(RUNNERS.map((r) => [r.state, []])) as unknown as Record<ParkLane, LaterRow[]>
  for (const lane of Object.keys(FOLDERS) as ParkLane[]) {
    for (const { name, text, md } of await folderFiles(io, f, 'later/' + FOLDERS[lane])) {
      const title = /^\*\*(.+?)\*\*/.exec(text.trim())?.[1]
      const queued = /^Queued: (\d{4}-(\d\d-\d\d \d\d:\d\d))$/m.exec(text)?.[2] ?? ''
      if (title) rows[lane].push({ title: plain(title), day: queued, valuable: /^Valuable: (.+)$/m.exec(text)?.[1] ?? '', id: name, ...(md ? { md } : {}) })
    }
    rows[lane].sort((a, b) => Number(a.day < b.day) - Number(a.day > b.day))
  }
  return rows
}
