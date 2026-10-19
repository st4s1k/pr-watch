// The groom session (the maintainer, 2026-10-07: "you can even groom the queue"; then, 2026-10-19, once a day was
// too slow: groom each time an item is added). After a pass applies items, one short session looks at the lists:
// it drops what it proves shipped or duplicated and asks the maintainer about the rest (runner/groom.py drop and ask;
// state/groom.json, the dev board's Waiting on the side). Two scopes: the queues (PR Watch's Queue, Bugs and Waiting;
// the feature and bug runners share one) and the tools' queue (the tools runner's own). A groom's drops start no
// groom: only an add does. What was added waits in a wants file until a session takes it; a lock keeps one session
// per scope, and the one that holds it runs what was added meanwhile. Pure: the runner's world comes in as a
// GroomWorld, the real one in groomworld.mjs.
import type { SessionEnd } from './session.ts'

export type Scope = 'queues' | 'tools'

export type GroomWorld = {
  t: string                                         // the tools root
  repo: string                                      // the pr-watch clone
  scope: Scope
  want(lines: string[]): void                       // "<list>\t<title>" lines added to the scope's wants file
  wanted(): string[]                                // the lines waiting there
  take(): string[]                                  // all the wanted lines, taken out in one step: an add made
                                                    // meanwhile is not lost, it waits for the next take
  lock(): boolean                                   // the scope's groom lock taken; one held by a dead pid is taken over
  unlock(): void
  groomed(): void                                   // state/.groomed: the last groom began now
  begin(): void                                     // groom.py begin <scope>: that scope's record afresh
  summary(): string                                 // groom.py summary <scope>: what the session did, in one line
  session(task: string, label: string): Promise<SessionEnd>   // one Claude session in the clone
  say(line: string): void                           // a queue.log line
}

const NAMES: Record<string, string> = { Queue: 'the Queue', Bugs: 'Bugs', tools: "the tools' queue" }

// What started the groom, from the "<list>\t<title>" lines: "1 added to the Queue, 2 to Bugs"
export function startedBy(lines: string[]): string {
  const counts = new Map<string, number>()          // in the order first seen
  for (const l of lines) counts.set(l.split('\t')[0]!, (counts.get(l.split('\t')[0]!) ?? 0) + 1)
  return [...counts].map(([list, n], i) => `${n} ${i ? '' : 'added '}to ${NAMES[list] ?? list}`).join(', ')
}

const END = 'Never end your reply while something of yours runs. End with exactly one last line: READY groom, or ' +
  'FAILED groom · <why>.'

// The groom session's task: <added> the new titles, read first
export function groomPrompt(t: string, repo: string, scope: Scope, added: string[]): string {
  const news = `New: ${added.map((a) => `"${a}"`).join('; ')}.`
  const keep = "Leave everything else as it is: never reorder (the runner does, by the rule), never change an item's " +
    'words, never touch code, commit or push.'
  if (scope === 'tools') {
    return 'An item was added to the pr-watch dev tools\' own queue, and the runner grooms it; you are that short ' +
      `session, started by the runner; nobody is watching. ${news} The list: work.md's "## Queue (in order)" ` +
      `(git -C ${t} fetch -q origin, then git -C ${t} show origin/main:./work.md) and the inbox's pending items ` +
      `(${t}/inbox/tools/*.item). Read the new items first. Check every item against ${t}/README.md and ${t}/specs/, ` +
      'and each new item against every other item. Shipped (what it asks is on main already: its code and tests, ' +
      `git -C ${t} log and the files in ${t}) or duplicated (another item asks the same; keep the one with the ` +
      "maintainer's words or the fuller spec), and proven: " +
      `${t}/runner/groom.py drop tools "<title start>" "<the proof in a few words: the commit or the other item>". ` +
      `Against a spec, or two items to merge: ${t}/runner/groom.py ask tools "<title start>" "<the spec or the ` +
      `other item, in a few words>"; the maintainer answers it. ${keep} ${END}`
  }
  return 'An item was added to the pr-watch queue, and the runner grooms its lists; you are that short session, ' +
    `started by the runner; nobody is watching. ${news} The lists: WORK.md's "## Queue (in order)", "## Bugs (in ` +
    'order)" and "## Waiting for the maintainer" on origin/main (git -C ' + repo + ' fetch -q origin, then git -C ' +
    `${repo} show origin/main:WORK.md) and the inbox's pending items (${t}/inbox/*.item, ${t}/inbox/bugs/*.item). ` +
    'Read the new items first. Check every item against DECISIONS.md (git -C ' + repo + ' show ' +
    'origin/main:DECISIONS.md, its lines starting "- **") and the newest decisions (git -C ' + repo + ' log -5 -p ' +
    'origin/main -- DECISIONS.md), and each new item against every other item. Shipped (what it asks is on main ' +
    'already: its code and tests, CHANGELOG.md, a release; git -C ' + repo + ' log --oneline -300, grep the code) ' +
    "or duplicated (another item asks the same; keep the one with the maintainer's words or the fuller spec), and " +
    `proven: ${t}/runner/groom.py drop <queue|bugs|waiting> "<title start>" "<the proof in a few words: the commit, ` +
    'the release or the other item>". Against a decision, or two items to merge: ' +
    `${t}/runner/groom.py ask <queue|bugs|waiting> "<title start>" "<the decision or the other item, in a few ` +
    `words>"; the maintainer answers it. ${keep} ${END}`
}

// After an add: <added> the titles just added to <list> (none: only what is wanted already). Runs a groom session
// for what is wanted while the scope's lock is ours, again for an add made meanwhile. How many sessions ran. A lock
// held by another runner: none, the wants kept; that holder's loop, or either runner's next pass, runs them. A
// session cut by the usage limit or the network wants its lines again and ends the loop
export async function groomOn(w: GroomWorld, list: string, added: string[]): Promise<number> {
  if (added.length) w.want(added.map((title) => `${list}\t${title}`))
  let ran = 0
  while (w.wanted().length && w.lock()) {
    try {
      const lines = w.take()
      if (!lines.length) break                      // the holder before us took them
      w.groomed()
      w.begin()
      w.say(`groom: ${startedBy(lines)}`)
      const end = await w.session(groomPrompt(w.t, w.repo, w.scope, lines.map((l) => l.split('\t')[1] ?? l)), 'groom')
      w.say(`groom: ${w.summary()}`)
      if (end.limited || end.offline) {             // cut by the usage limit or the network: wanted again, the next
        w.want(lines)                               // pass tries it (no loop here: it would spin)
        break
      }
      ran++
    } finally {
      w.unlock()
    }
  }
  return ran
}
