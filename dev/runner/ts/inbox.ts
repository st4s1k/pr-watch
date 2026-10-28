// The queue a build starts from (it was run-queue.sh's apply_inbox and next_item): the inbox's new items and removals
// put into the queue folder (dev/queue/<lane>/; the queue's own commits there are the folder's, queuedir.mjs), the
// titles of the items added (the groom looks at those: groom.ts), the first item of the list, its title and what its
// builds are counted by. Pure: the runner's world comes in as an InboxWorld and a SaveWorld (the loop's fetch and main),
// the real ones from cli.mjs (buildworld.mjs).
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
  mainHead(): string                                // origin/main's sha
}

const REFUSED = /^not (queued|dropped): /           // a file inbox-take did not take, and why

// The inbox applied: the titles of the items it added (a removal adds none)
export function applyInbox(w: InboxWorld): string[] {
  const applied = w.applyInbox()
  if (!applied.ok) w.say('  inbox not applied: inbox-take failed (its error above in queue.log)')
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
