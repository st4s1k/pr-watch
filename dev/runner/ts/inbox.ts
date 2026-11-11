// The queue a build starts from (it was run-queue.sh's apply_inbox and next_item): the inbox's new items put into the
// queue folder (dev/queue/<lane>/; the queue's own commits there are the folder's, queuedir.mjs), the titles of the
// items added (the groom looks at those: board-window/src/cmds/groomrun.rs), and what its builds are counted by. Pure: the runner's world comes
// in as an InboxWorld and a SaveWorld (the loop's fetch and main), the real ones from cli.mjs (buildworld.mjs).

export type InboxWorld = {
  applyInbox(): { ok: boolean; out: string }        // the inbox put into the queue folder (its errors in queue.log)
  say(line: string): void                           // a queue.log line
}

export type SaveWorld = {
  fetch(): void                                     // git fetch origin in ../pr-watch, its SSH noise left out
  mainHead(): string                                // origin/main's sha
}

// A queue item as the loop reads it: its title as written and its own file's text
export type Queued = { title: string; text: string }

// The inbox applied; the groom finds the items added in the folder itself (folderAdded), so none are named here
export function applyInbox(w: InboxWorld): string[] {
  if (!w.applyInbox().ok) w.say('  inbox not applied: inbox-take failed (its error above in queue.log)')
  return []
}

const words = (text: string) => text.split(/\s+/).filter(Boolean).join(' ')

// What the runner counts an item's builds by (pass.ts's tries): its whole text, title and body, its words on one line.
// A part built writes "Part N built" in the item's file, so its text moves; '' when there is no item
export const stateOf = (q?: Queued) => words(q?.text ?? '')
