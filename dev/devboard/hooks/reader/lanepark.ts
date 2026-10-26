// What each lane's Parked part lists (the maintainer, 2026-10-24: "parked (with un park on hover, and park on hover from
// queue somehow)"). The app lanes' parks are entries under WORK.md's "Waiting for the maintainer" (runner/ts/parkitem.ts:
// "Parked by the queue runner on <time>: <why>; its build is … Its text: `dev/parked/<name>.item`"); each lands in its
// lane: the tests' by the inbox its entry says, a bug by its file's tag, else Features. An entry by hand has no such
// words: Features, its question as why, no file, so no Unpark. Every lane's parks and cuts are files in
// dev/queue/parked/<lane>/ ("Parked: <time> · <why>" last, "cut: <why>" for a cut item, runner/ts/queuedir.mjs); the
// tools' old entries in work.md follow its files. Newest first. Pure but for the
// reads.
import type { Parked } from '../model.ts'
import { mdhm, iso } from './clock.ts'
import type { Io } from './io.ts'
import type { Files } from './paths.ts'
import type { AppLane } from './lanedone.ts'
import { plain } from './text.ts'

export type ParkLane = AppLane | 'tools'
// day: "10-24 09:12", '' for an entry by hand; file: where its text is, none when it cannot be put back
export type ParkedRow = { title: string; day: string; why: string; file?: string }
export type ParkRows = Partial<Record<ParkLane, ParkedRow[]>>

// "Parked by the queue runner on 2026-10-24 23:37: <why>" up to where the entry tells its build or branch
const PARKED_ENTRY = /Parked by the (?:queue|bug|tests|tools) runner on (\d{4}-\d\d-\d\d \d\d:\d\d): (.*?)(?:; its build is|; nothing was built|\. Its branch|\. Nothing was committed)/
export const TEXT_FILE = /`dev\/parked\/([^`/]+\.item)`/
const TAG = /\*\(\w+ · (\w+)\)\*/

// A runner's entry as a row (no file yet); null for one by hand
export function entryRow(p: Parked): ParkedRow | null {
  const m = PARKED_ENTRY.exec(p.text ?? '')
  const at = m ? iso(m[1]!) : null
  return m && at ? { title: plain(p.title), day: mdhm(at), why: m[2]!.trim() } : null
}

// The lane an app entry belongs to: the tests' says its inbox; else its file's tag (a bug); else Features
export function appLane(text: string, itemText: string): AppLane {
  if (text.includes('dev/inbox/tests/')) return 'testfix'
  return TAG.exec(itemText)?.[1] === 'bug' ? 'bugs' : 'queue'
}

// A parked file of the tools' folder as a row: its title, its time and why from its last line
export function folderRow(file: string, text: string): ParkedRow | null {
  const m = /\nParked: (\d{4}-\d\d-\d\d \d\d:\d\d) · ([^\n]*)\s*$/.exec(text)
  const at = m ? iso(m[1]!) : null
  const title = /^\*\*(.+?)\*\*/.exec(text.trim())?.[1]
  return m && at && title ? { title: plain(title), day: mdhm(at), why: m[2]!.trim(), file } : null
}

// A lane's folder under dev/queue/parked/
const FOLDERS: Record<ParkLane, string> = { queue: 'app', bugs: 'bugs', testfix: 'tests', tools: 'tools' }

const newest = (rows: ParkedRow[]) => [...rows].sort((a, b) => Number(a.day < b.day) - Number(a.day > b.day))

// Each lane's parked rows: <app> the entries under WORK.md's Waiting, <tools> work.md's, <queued> the titles in the three
// app queues (a row whose item is queued again is a half-done Unpark: left out); each lane's folder of files too
export async function lanePark(io: Io, f: Files, app: Parked[], tools: Parked[], queued: string[]): Promise<ParkRows> {
  const back = new Set(queued.map((t) => plain(t)))
  const rows: Record<ParkLane, ParkedRow[]> = { queue: [], bugs: [], testfix: [], tools: [] }
  for (const p of app) {
    const row = entryRow(p)
    if (row && back.has(row.title)) continue
    const name = TEXT_FILE.exec(p.text ?? '')?.[1]
    const file = name ? io.tools + '/parked/' + name : ''
    const itemText = file ? (await io.read(file)) ?? '' : ''
    rows[appLane(p.text ?? '', itemText)].push(row ? { ...row, ...(file ? { file } : {}) } : { title: plain(p.title), day: '', why: p.question })
  }
  for (const lane of Object.keys(FOLDERS) as ParkLane[]) {
    const folder = f.queue + '/parked/' + FOLDERS[lane]
    const files = (await io.list(folder)).map((e) => e.name).filter((n) => n.endsWith('.item') && !n.startsWith('.'))
    for (const name of files) {
      const row = folderRow(folder + '/' + name, (await io.read(folder + '/' + name)) ?? '')
      if (row && !(lane !== 'tools' && back.has(row.title))) rows[lane].push(row)
    }
  }
  rows.tools = newest(rows.tools)
  rows.tools.push(...tools.map((p) => entryRow(p) ?? { title: plain(p.title), day: '', why: p.question }))
  for (const lane of ['queue', 'bugs', 'testfix'] as const) rows[lane] = newest(rows[lane])
  return rows
}
