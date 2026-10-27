// run-queue.sh tools-flight <stage> [--item TITLE] [--note WORDS] [--link URL] [--branch NAME] [--by hand|runner]
// [--if STAGE] [--failed WHAT] [--to FILE]: what a tools build is doing now, for the dev board's Dev tools fold (its In
// flight). Whoever builds a tools item (the tools runner, runner/tools-runner.sh, or someone by hand) runs it
// as each stage begins:
//
//   build   the item is being built            check   its tests, the type check, the plugin check
//   merge   it goes onto main and is pushed (--note says on what it waits: "waits for the layout switch")
//   live    on main; it waits for the clone to take it, or for the runners' restart (--note says what waits)
//   done    it is live (the board reloads by itself when its files change)
//   clear   nothing is in flight any more (the item was parked): the record goes
//
// --item names a new item by its title, or the start of it: its full title, size and kind come from the queue
// folder's item.
// Without --item the stage moves on for the item already there. --by says who builds it, the board's "built by the tools
// runner" or "built by hand" (a new item: runner unless named; then kept). --if: only when the item is at
// that stage now (the tools runner's "done" once its restart is over). --link: a web page for the stage, as the note,
// kept only by the call that names it (a cloud session's, while it builds the item: runner/ts/cloud.ts). --failed: the
// check failed on WHAT ("tests", "type check") and a fix session is on it; the record keeps the failure's time
// (failed.at) for the board, and only the call that names it (the next check call, or another stage, drops it). Writes
// state/tools-flight.json (--to another file) whole: a temp file beside it, then a rename. Each stage keeps when it
// began (at), so the board says how long each took. Pure: tools/tools-flight.mjs reads and writes.

export const STAGES = ['build', 'check', 'merge', 'live', 'done']
export const USAGE = 'tools-flight <stage> [--item TITLE] [--note WORDS] [--link URL] [--branch NAME] [--by hand|runner] ' +
  '[--if STAGE]'
const ITEM = /^\*\*([^*]+)\*\* \*\((\w+) · (\w+)\)\*/

export type Flight = Record<string, unknown>
type Found = [title: string, size: string, kind: string]

// The value after <name> in the command line (not its last word), else <fallback>
export const arg = (args: string[], name: string, fallback = '') =>
  args.slice(0, -1).includes(name) ? args[args.indexOf(name) + 1] ?? fallback : fallback

const str = (v: unknown) => (typeof v === 'string' ? v : '')
const noDots = (s: string) => s.replace(/\.+$/, '')

// (title, size, kind) of the queue folder's item whose title starts so; (start, '', '') when none does. <texts>: the
// items' files
export function findItem(start: string, texts: string[]): Found {
  const all = texts.map((text) => ITEM.exec(text)).filter((x) => x !== null)   // each file's first line
  const want = noDots(start)
  const m = all.find((x) => noDots(x[1] ?? '') === want) ?? all.find((x) => (x[1] ?? '').startsWith(want))   // the whole title first
  return m ? [m[1] ?? '', m[2] ?? '', m[3] ?? ''] : [start, '', '']
}

// A time as the record keeps it: local, to the second, with its offset ("2026-10-07T17:32:05+03:00")
export function zoned(at: Date) {
  const pad = (n: number) => String(n).padStart(2, '0')
  const off = -at.getTimezoneOffset()
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}T${pad(at.getHours())}:${pad(at.getMinutes())}:` +
    `${pad(at.getSeconds())}${off < 0 ? '-' : '+'}${pad(Math.floor(Math.abs(off) / 60))}:${pad(Math.abs(off) % 60)}`
}

// The record after <args> (its stage first), from the one there (<old>, {} for none); 'skip' when --if names another
// stage; an error line when no item is in flight. <find>: an item named by its start, from the queue folder
export function moved(old: Flight, args: string[], find: (start: string) => Found, now: Date): Flight | 'skip' | Error {
  const stage = args[0] ?? ''
  if (arg(args, '--if') && old.stage !== arg(args, '--if')) return 'skip'
  const item = arg(args, '--item')
  if (item) {
    const [title, size, kind] = find(item)
    if (noDots(title) !== noDots(str(old.item))) old = {}
    old = Object.assign(old, { item: title, size: size || old.size || '', kind: kind || old.kind || '', by: old.by ?? 'runner' })
  }
  if (!old.item) return new Error('no item in flight: name it with --item')
  const when = zoned(now)
  const at: Record<string, unknown> = { ...(old.at && typeof old.at === 'object' ? old.at : {}) }
  if (old.stage !== stage) at[stage] = when
  else if (!(stage in at)) at[stage] = old.since || when       // the same stage again: a new note, the same start
  const record: Flight = { ...old, stage, since: at[stage], note: arg(args, '--note'), link: arg(args, '--link'),
    branch: arg(args, '--branch', str(old.branch)), by: arg(args, '--by', typeof old.by === 'string' ? old.by : 'runner'), at }
  delete record.failed
  if (arg(args, '--failed')) record.failed = { what: arg(args, '--failed'), at: when }
  return record
}

// What the call prints: the item, its stage, its note
export const flightLine = (r: Flight) => `${str(r.item)} · ${str(r.stage)}` + (r.note ? ` · ${str(r.note)}` : '')
