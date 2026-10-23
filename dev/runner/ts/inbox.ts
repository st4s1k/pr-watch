// The queue a build starts from (it was run-queue.sh's apply_inbox, next_item and save_queue): the inbox's new items
// and removals put in WORK.md in one commit on top of the item's base, the runner's list put in its order with them
// (the groom's order: "Pinned: first" on top, then the queue rule; each move in queue.log); the inbox files it took,
// moved to done only once that commit is on main (buildloop.ts pushes it alone before the build: 2026-10-07, a build
// cut by the usage limit took five changes with it); the first item of that list as of the commit, its title and what
// its builds are counted by; and Stop's save of a base that is one WORK.md-only commit on main. Pure: the runner's
// world comes in as an InboxWorld and a SaveWorld, the real ones from cli.mjs (buildworld.mjs).
import { section } from '../../devboard/hooks/reader/queue.ts'
import { BOLD } from '../../devboard/hooks/reader/text.ts'

export type InboxWorld = {
  queueTree(commit: string): boolean                // the queue's own folder (../pr-watch-work/queue, the bug runner's
                                                    // ../pr-watch-work/queue-bugs) clean at <commit>
  applyInbox(): { ok: boolean; out: string }        // run-queue.sh inbox-apply on that WORK.md: for each file applied,
                                                    // its title (or "dropped <title start>"), a tab and its name;
                                                    // "not queued: " or "not dropped: " for a file not applied; its
                                                    // errors in queue.log
  sortList(): string[]                              // run-queue.sh groom sort on the runner's list: each move, "7 → 3
                                                    // <title>", each item numbered, "numbered (it was a bullet): …",
                                                    // each item given its Queued line, "stamped from git: …"
  commitQueue(message: string): string              // WORK.md committed there: its sha, '' when it could not
  takeInbox(files: string[]): void                  // those inbox files moved to done/: their change is on main
  say(line: string): void                           // a queue.log line
  queueError?(): string                             // why the last queueTree or commitQueue failed, '' when it did not
}

// What a pass took: the commit the next item builds on, the inbox files in it (none when nothing changed) and the
// titles of the items added (a removal adds none; the groom looks at those: groom.ts)
export type Taken = { commit: string; files: string[]; added: string[] }

export type SaveWorld = {
  fetch(): void                                     // git fetch origin in ../pr-watch, its SSH noise left out
  parentOf(sha: string): string                     // '' when none
  mainHead(): string                                // origin/main's sha
  changedIn(sha: string): string[]                  // the files that commit changed
  pushMain(sha: string): boolean                    // git push origin <sha>:main
  say(line: string): void
}

const REFUSED = /^not (queued|dropped): /           // a file inbox-apply did not apply, and why

// On top of <commit>, one commit the next item builds on: the inbox's items and removals, then the list in its order.
// That commit and the inbox files it took, or <commit> and none when nothing changed. <file>: the queue's file, the
// commit's first word (the tools runner's: work.md)
export function applyInbox(w: InboxWorld, commit: string, file = 'WORK.md'): Taken {
  const none: Taken = { commit, files: [], added: [] }
  if (!w.queueTree(commit)) return sayOnce(w, 'inbox not applied', none)
  const applied = w.applyInbox()
  if (!applied.ok) w.say('  inbox not applied: inbox-apply failed (its error above in queue.log)')
  const lines = applied.out.split('\n').filter((l) => l.trim())
  for (const l of lines.filter((l) => REFUSED.test(l))) w.say(`  ${l}`)   // never silent
  const took = lines.filter((l) => !REFUSED.test(l)).map((l) => l.split('\t'))
  const groomed = w.sortList()
  const moved = groomed.filter((m) => /^\d+ → /.test(m)).length   // "7 → 3 <title>": a title's own → is no move
  const numbered = groomed.filter((m) => m.startsWith('numbered ')).length   // "numbered (it was a bullet): <title>"
  const stamped = groomed.filter((m) => m.startsWith('stamped ')).length     // "stamped from git: <title>"
  const turns = groomed.filter((m) => m.startsWith('turn ')).map((m) => m.slice(5))   // "turn S": the lists' next turns
  for (const m of groomed) {
    if (m.startsWith('turn ')) continue            // said below with the count of moves
    w.say(m.startsWith('waited ') ? `  ${m}` : `  groomed: ${m}`)
  }
  if (moved && turns.length) w.say(`  groomed: turn ${turns.join('/')}, ${moved} moved`)
  const parts = [...(took.length ? [`queued ${took.map(([what]) => what).join('; ')}`] : []),
    ...(moved ? [`groomed: ${moved} moved by the queue rule`] : []),
    ...(numbered ? [`numbered: ${numbered} written as a bullet`] : []),
    ...(stamped ? [`Queued stamps from git: ${stamped}`] : [])]
  const made = parts.length ? w.commitQueue(`${file}: ${parts.join('; ')}`) : ''
  if (!made && parts.length) return sayOnce(w, '', none)
  lastSaid.delete(w)
  const added = took.map(([what]) => what!).filter((what) => !what.startsWith('dropped '))
  return made ? { commit: made, files: took.map(([, file]) => file).filter((f): f is string => !!f), added } : none
}

// A failure of the queue folder said in queue.log once, until a pass works (never a silent idle: 2026-10-19)
const lastSaid = new WeakMap<InboxWorld, string>()
function sayOnce(w: InboxWorld, prefix: string, taken: Taken): Taken {
  const why = w.queueError?.()
  if (!why) return taken
  const line = prefix ? `  ${prefix}: ${why}` : `  ${why}`
  if (lastSaid.get(w) !== line) w.say(line)
  lastSaid.set(w, line)
  return taken
}

// The name an applied inbox file has now, among the inbox's <names>: its own, else the one queue-add gave it moving
// it down a place while it waited for main (01-a.item now 02-a.item); '' when it is gone
export function nowNamed(name: string, names: string[]): string {
  const rest = (n: string) => n.replace(/^\d+-/, '')
  return names.includes(name) ? name
    : names.filter((n) => n.endsWith('.item') && rest(n) === rest(name)).sort((a, b) => Number(a > b) - Number(a < b))[0] ?? ''
}

// The first item of WORK.md's "## <list> (in order)" as it is written, up to a blank line or the next item; '' when
// the list is empty or not there
function firstBlock(text: string, list: string): string {
  const body = section(`\n${text}`, `${list} (in order)`)   // its head may be the file's first line
  const at = body.search(/^1\. \*\*/m)
  return at < 0 ? '' : body.slice(at).split(/\n(?=\s*\n|\d+\. )/)[0]!
}

const words = (text: string) => text.split(/\s+/).filter(Boolean).join(' ')

// That item's bold title, one that runs onto its next line read whole (a * inside it too); with no closing ** in the
// item, its first line as it is; '' when there is none
export function firstItem(text: string, list: string): string {
  const item = firstBlock(text, list)
  const title = new RegExp(String.raw`^1\. ` + BOLD).exec(words(item))
  return title ? title[1]! : item.split('\n')[0]!
}

// Each runner's own line of "## In progress", by its list (runner/ts/nextline.ts)
const NEXT: Record<string, string> = { Queue: 'Next:', Bugs: 'Next bug:' }

// What the runner counts that item's builds by (pass.ts's tries): its whole text, title and body, its words on one
// line, then the runner's own line of "## In progress". A part built writes "Part N built" in the item and names the
// next part on that line (the one-look item's parts 1 and 2 wrote the first, parts 3 and 4 only the second); '' when
// there is no item
export function itemState(text: string, list: string): string {
  const item = words(firstBlock(text, list))
  const own = NEXT[list] ?? 'Next:'
  const next = section(`\n${text}`, 'In progress').split('\n').find((l) => l === own || l.startsWith(`${own} `))
  return item ? `${item}\n${next ?? ''}` : ''
}

const QUEUE_FILES = ['WORK.md', 'dev/tests-work.md']   // the files a queue commit changes: the lists' (the tests runner's own)

// Stop's end must not lose the inbox items applied in a killed build's base: that base pushed when it is one
// WORK.md-only (or dev/tests-work.md-only) commit on main. True when it was
export function saveQueue(w: SaveWorld, base: string): boolean {
  w.fetch()
  const parent = w.parentOf(base)
  if (!parent || parent !== w.mainHead()) return false
  if (!QUEUE_FILES.includes(w.changedIn(base).join('\n')) || !w.pushMain(base)) return false
  w.say('  pushed the queue change (the build did not finish)')
  return true
}
