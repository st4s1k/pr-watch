// The queue a build starts from (it was run-queue.sh's apply_inbox, next_item and save_queue): the inbox's new items
// and removals put in WORK.md in one commit on top of the item's base, the runner's list put in its order with them
// (runner/groom.py: "Pinned: first" on top, then the queue rule; each move in queue.log); the first item of that list
// as of the commit; and the commit pushed alone when the build did not finish, so the queue loses nothing (2026-10-03:
// a failed trial lost 7). Pure: the runner's world comes in as an InboxWorld and a SaveWorld, the real ones from
// cli.mjs (buildworld.mjs).
import { section } from '../../devboard/hooks/reader/queue.ts'

export type InboxWorld = {
  queueTree(commit: string): boolean                // the queue's own folder (../pr-watch-queue, the bug runner's
                                                    // ../pr-watch-queue-bugs) clean at <commit>
  applyInbox(): { ok: boolean; out: string }        // runner/inbox-apply.py on that WORK.md: a title a line for each
                                                    // item queued, "not queued: " or "not dropped: " for a file not
                                                    // applied; its errors in queue.log
  sortList(): string[]                              // runner/groom.py sort on the runner's list: each move, "7 → 3 <title>"
  commitQueue(message: string): string              // WORK.md committed there: its sha, '' when it could not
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

const REFUSED = /^not (queued|dropped): /           // a file inbox-apply.py did not apply, and why

// On top of <commit>, one commit the next item builds on: the inbox's items and removals, then the list in its order.
// That commit's sha, or <commit> when nothing changed
export function applyInbox(w: InboxWorld, commit: string): string {
  if (!w.queueTree(commit)) return commit
  const applied = w.applyInbox()
  if (!applied.ok) w.say('  inbox not applied: runner/inbox-apply.py failed (its error above in queue.log)')
  const lines = applied.out.split('\n').filter((l) => l.trim())
  for (const l of lines.filter((l) => REFUSED.test(l))) w.say(`  ${l}`)   // never silent
  const titles = lines.filter((l) => !REFUSED.test(l))
  const moved = w.sortList()
  for (const m of moved) w.say(`  groomed: ${m}`)
  const parts = [...(titles.length ? [`queued ${titles.join('; ')}`] : []),
    ...(moved.length ? [`groomed: ${moved.length} moved by the queue rule`] : [])]
  return parts.length ? w.commitQueue(`WORK.md: ${parts.join('; ')}`) || commit : commit
}

// The first item of WORK.md's "## <list> (in order)": its bold title, one that runs onto its next line read whole (a
// * inside it too); with no closing ** in the item, its first line as it is; '' when the list is empty or not there
export function firstItem(text: string, list: string): string {
  const body = section(`\n${text}`, `${list} (in order)`)   // its head may be the file's first line
  const at = body.search(/^1\. \*\*/m)
  if (at < 0) return ''
  const item = body.slice(at).split(/\n(?=\s*\n|\d+\. )/)[0]!   // up to a blank line or the next item
  const title = /^1\. \*\*([\s\S]+?)\*\*/.exec(item)
  return title ? title[1]!.split(/\s+/).filter(Boolean).join(' ') : item.split('\n')[0]!
}

// A build that did not finish must not lose the inbox items applied in its base: that base pushed when it is one
// WORK.md-only commit on main. True when it was
export function saveQueue(w: SaveWorld, base: string): boolean {
  w.fetch()
  const parent = w.parentOf(base)
  if (!parent || parent !== w.mainHead()) return false
  if (w.changedIn(base).join('\n') !== 'WORK.md' || !w.pushMain(base)) return false
  w.say('  pushed the queue change (the build did not finish)')
  return true
}
