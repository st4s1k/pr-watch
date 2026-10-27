// The queue a build starts from (it was run-queue.sh's apply_inbox, next_item and save_queue): the inbox's new items
// and removals put into the queue folder (dev/queue/<lane>/; the queue's own commits there are the folder's, queuedir.mjs),
// the titles of the items added (the groom looks at those: groom.ts), the first item of the list, its title and what
// its builds are counted by; and Stop's save of a base that is one old WORK.md-only commit on main. Pure: the runner's
// world comes in as an InboxWorld and a SaveWorld, the real ones from cli.mjs (buildworld.mjs).
import { section } from '../../devboard/hooks/reader/queue.ts'
import { BOLD } from '../../devboard/hooks/reader/text.ts'

export type InboxWorld = {
  applyInbox(): { ok: boolean; out: string }        // the inbox put into the queue folder: for each file applied, its
                                                    // title (or "dropped <title start>"), a tab and its name; "not
                                                    // queued: " or "not dropped: " for a file not applied; its errors
                                                    // in queue.log
  say(line: string): void                           // a queue.log line
}

export type SaveWorld = {
  fetch(): void                                     // git fetch origin in ../pr-watch, its SSH noise left out
  parentOf(sha: string): string                     // '' when none
  mainHead(): string                                // origin/main's sha
  changedIn(sha: string): string[]                  // the files that commit changed
  pushMain(sha: string): boolean                    // git push origin <sha>:main
  say(line: string): void
}

const REFUSED = /^not (queued|dropped): /           // a file inbox-apply did not apply, and why

// The inbox applied: the titles of the items it added (a removal adds none)
export function applyInbox(w: InboxWorld): string[] {
  const applied = w.applyInbox()
  if (!applied.ok) w.say('  inbox not applied: inbox-apply failed (its error above in queue.log)')
  const lines = applied.out.split('\n').filter((l) => l.trim())
  for (const l of lines.filter((l) => REFUSED.test(l))) w.say(`  ${l}`)   // never silent
  return lines.filter((l) => !REFUSED.test(l)).map((l) => l.split('\t')[0]!).filter((what) => !what.startsWith('dropped '))
}

// The first item of the list "## <list> (in order)" as it is written, up to a blank line or the next item; '' when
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

// What the runner counts that item's builds by (pass.ts's tries): its whole text, title and body, its words on one
// line. A part built writes "Part N built" in the item's file, so its text moves; '' when there is no item
export function itemState(text: string, list: string): string {
  return words(firstBlock(text, list))
}

const QUEUE_FILES = ['WORK.md', 'dev/tests-work.md']   // the files a queue commit changes: the lists' (the tests runner's own)

// Stop's end pushes a killed build's base when it is one WORK.md-only (or dev/tests-work.md-only) commit on main. True
// when it was. No such commit is made now (the queue is a folder); it goes with WORK.md's lists, in part 4
export function saveQueue(w: SaveWorld, base: string): boolean {
  w.fetch()
  const parent = w.parentOf(base)
  if (!parent || parent !== w.mainHead()) return false
  if (!QUEUE_FILES.includes(w.changedIn(base).join('\n')) || !w.pushMain(base)) return false
  w.say('  pushed the queue change (the build did not finish)')
  return true
}
