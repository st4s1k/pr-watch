// The groom session (the maintainer, 2026-10-07: "you can even groom the queue"; then, 2026-10-19, once a day was
// too slow: groom each time an item is added). After a pass applies items, one short session looks at the lists:
// it drops what it proves shipped or duplicated and decides the rest itself (run-queue.sh groom drop, move and words;
// state/groom.json). Two scopes: the queues (PR Watch's Queue, Bugs and Waiting;
// the feature and bug runners share one) and the tools' queue (the tools runner's own). A groom's drops start no
// groom: only an add does. What was added waits in a wants file until a session takes it; a lock keeps one session
// per scope, and the one that holds it runs what was added meanwhile. Pure: the runner's world comes in as a
// GroomWorld, the real one in groomworld.mjs.
import { DEV } from './flow.ts'
import type { FlowWorld } from './flowlook.ts'
import { acted } from './groomsort.ts'
import type { SessionEnd } from './session.ts'

export type Scope = 'queues' | 'tools' | 'all'      // all: the model sweep's, every lane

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
  begin(): void                                     // groom begin <scope>: that scope's record afresh
  summary(): string                                 // groom summary <scope>: what the session did, in one line
  tell(line: string): ReturnType<FlowWorld['tell']>   // a line told to the dev chat (pr-watch-dev): { status: sent | ..., why }
  clean(titles: string[]): boolean                  // prw-dev run groom-check add: the code finds nothing about these items, no session
  sweepTask(): { kind: string; count: number; prompt: string } | null   // groom-check sweep: the task of a sweep that is due (marked as
                                                    // begun by asking), else null
  session(task: string, label: string): Promise<SessionEnd>   // one Claude session in the clone
  say(line: string): void                           // a queue.log line
}

const NAMES: Record<string, string> = { Queue: 'the Queue', Bugs: 'Bugs', Refactor: 'the Refactor lane', tools: "the tools' queue" }

// What started the groom, from the "<list>\t<title>" lines: "1 added to the Queue, 2 to Bugs"
export function startedBy(lines: string[]): string {
  const counts = new Map<string, number>()          // in the order first seen
  for (const l of lines) counts.set(l.split('\t')[0]!, (counts.get(l.split('\t')[0]!) ?? 0) + 1)
  return [...counts].map(([list, n], i) => `${n} ${i ? '' : 'added '}to ${NAMES[list] ?? list}`).join(', ')
}

// The groom asks nothing (the maintainer, 2026-11-08 19:00: "groom should not ask questions, ever, it shoudl be an independent
// operator, it grooms, it's responsibility is grooming, not doubting itself"): each case has an action it takes alone
export const DECIDE = 'You decide every case yourself and ask nobody; report what you did, never a question. ' +
  'When two decisions disagree, the newer decision wins; a Needs loop is broken by the DECISIONS order, the item the older ' +
  'decision rules keeps its place. What no decision settles stays as it is. '

const END = 'Never end your reply while something of yours runs. End with exactly one last line: READY groom, or ' +
  'FAILED groom · <why>.'

// The rules the session carries out itself (the maintainer, 2026-10-20: the queue was grouped by hand, "make sure what
// we did now with the queue becomes part of the grooming session"): three folds, a pin that is moved. How a
// fold is done the same in both scopes: queue-add for the merged item, groom drop for each part (their queues are the
// folders dev/queue/<lane>/)
function foldRules(t: string, repo: string, scope: Scope): string {
  const lane = scope === 'tools' ? '--lane tools' : '[--lane bugs for a Bugs item, --lane refactor for a Refactor item]'
  const drop = scope === 'tools' ? 'tools' : '<queue|bugs|refactor>'
  const how = 'To fold: put the merged item in a file and run ' +
    `${t}/run-queue.sh queue-add <name> <file> ${lane} --force, then for each part still queued ${t}/run-queue.sh groom ` +
    `drop ${drop} "<part title start>" "folded into <the merged title>"` +
    (scope === 'tools' ? '.' : ' (a part still pending in the inbox: delete its file instead).')
  return 'Then carry out these rules yourself. ' +
    '(a) two or more S · docs items fold into one docs item. ' +
    '(b) two or more small refactor items (title starting "Move-out:", S or M) fold into an open wave of at most 6 ' +
    'parts, or a new wave; L and XL stay alone. ' +
    '(c) a pin that puts a refactor ahead of an unpinned fix, bug or visible item is moved: pin the chain\'s head ' +
    'right after the last such item (Pinned: right after "<title>"). ' +
    `(d) an item's kind follows the Kinds line in ${repo}/WORK.md's Rules for building; a wrong kind you fix yourself ` +
    `(${t}/run-queue.sh groom words: the item's text with the right kind). ` +
    `${how} The merged item keeps every part's facts and every maintainer line (Confirmed, Spec, Pinned, Placed) and ` +
    'the oldest ' +
    "part's Queued: line. " +
    "An item whose code a queued spec's later step rewrites anyway is left as it is, never dropped. " +
    'A queued app item that names a loose file for new code (new code goes in bin/<feature>/), or asks to raise ' +
    'tests/architecture.json, is rewritten to follow the rule (groom words). ' +
    'An item is about 10 lines: what you\'ll see first, then the smallest build; an XL is split into parts, each its own item (a fold, an item with several content files, is built whole in one session, XL too).'
}

// The groom session's task: <added> the new titles, read first
export function groomPrompt(t: string, repo: string, scope: Scope, added: string[]): string {
  const news = `New: ${added.map((a) => `"${a}"`).join('; ')}.`
  const list = scope === 'tools' ? 'tools' : '<queue|bugs|refactor>'
  const moves = `A later or parked item whose reason is gone (an item done, an empty lane, a decision hold that ended) goes ` +
    `back: ${t}/run-queue.sh groom move ${list} "<title start>" queued "<why>"; a queued item that disagrees with a decision ` +
    `and is still valuable goes to later: ... later "<why>". Order only with a need, a pin or "Placed: last". `
  const keep = moves + DECIDE + 'Leave everything else as it is: never change an item\'s words, except inside these folds ' +
    'and for a kind or a rule above, never touch code, commit or push.'
  const folds = foldRules(t, repo, scope)
  const overlap = `For each new item run ${t}/run-queue.sh overlap "<title start>". It names the items that mention the same files: ` +
    'fold two items only when both change the same code (the same function, command or screen part) for the same goal, or ask the same thing. ' +
    'A file both only name is no reason to fold: run-queue.sh, README, DECISIONS, CHANGELOG, or a mod.rs, lib.rs or main.rs list. ' +
    'Items linked by Needs stay apart. '
  if (scope === 'tools') {
    return 'An item was added to the pr-watch dev tools\' own queue, and the runner grooms it; you are that short ' +
      `session, started by the runner; nobody is watching. ${news} The list: the item files in ${t}/queue/tools/ ` +
      '(one file per item; the runner reads them in the queue rule\'s order). Read the new items first. ' + overlap +
      `Check every item against ${t}/README.md and ${t}/specs/, ` +
      'and each new item against every other item. Shipped (what it asks is on main already: its code and tests, ' +
      `git -C ${t} log and the files in ${t}) or duplicated (another item asks the same; keep the one with the ` +
      "maintainer's words or the fuller spec), and proven: " +
      `${t}/run-queue.sh groom drop tools "<title start>" "<the proof in a few words: the commit or the other item>". ` +
      `${folds} ${keep} ${END}`
  }
  return 'An item was added to the pr-watch queue, and the runner grooms its lists; you are that short session, ' +
    `started by the runner; nobody is watching. ${news} The lists: the item files of the app queue (${t}/queue/app/), ` +
    `the Bugs (${t}/queue/bugs/), the Refactor lane (${t}/queue/refactor/), the parked ones that wait for the maintainer (${t}/queue/parked/app/, ` +
    `${t}/queue/parked/bugs/, ${t}/queue/parked/refactor/) and the later ones (${t}/queue/later/app/, ${t}/queue/later/bugs/, ` +
    `${t}/queue/later/refactor/), one file per item, and the inbox's pending items (${t}/inbox/*.item, ` +
    `${t}/inbox/bugs/*.item). ` +
    'Read the new items first. ' + overlap + 'Check every item against DECISIONS.md (git -C ' + repo + ' show ' +
    'origin/main:DECISIONS.md, its lines starting "- **") and the newest decisions (git -C ' + repo + ' log -5 -p ' +
    'origin/main -- DECISIONS.md), and each new item against every other item. Shipped (what it asks is on main ' +
    'already: its code and tests, CHANGELOG.md, a release; git -C ' + repo + ' log --oneline -300, grep the code) ' +
    "or duplicated (another item asks the same; keep the one with the maintainer's words or the fuller spec), and " +
    `proven: ${t}/run-queue.sh groom drop <queue|bugs|refactor> "<title start>" "<the proof in a few words: the commit, ` +
    'the release or the other item>". ' + `${folds} ${keep} ${END}`
}

// What a groom session did, said in queue.log as "groom: <summary>" and told to the dev chat once when it did something (a
// count above 0); one that did nothing tells nobody. A chat that is not reached is one queue.log line
export function report(w: GroomWorld): void {
  const done = w.summary()
  w.say(`groom: ${done}`)
  if (!acted(done)) return
  const told = w.tell(`groom: ${done}`)
  if (told.status !== 'sent') w.say(`groom: ${DEV} not reached (${told.why})`)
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
      const titles = lines.map((l) => l.split('\t')[1] ?? l)
      if (w.clean(titles)) {                        // the code check finds nothing (the maintainer, 2026-11-06 10:37: "yes to both
        w.say(`groom: ${startedBy(lines)}: the code check found nothing, no session`)   // groom questions"): the model is skipped
        continue
      }
      w.groomed()
      w.begin()
      w.say(`groom: ${startedBy(lines)}`)
      const end = await w.session(groomPrompt(w.t, w.repo, w.scope, titles), 'groom')
      report(w)
      if (end.limited || end.offline || end.login) {   // cut by the usage limit, the network or the login: wanted again, the next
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

// The model sweep (the maintainer, 2026-11-06 10:37): when the Rust code check says one is due (a short list once a day, every
// live item once a week; board-window/src/cmds/groomcheck/), one session reads the list it built. The scope's lock keeps it
// from an add's groom; a held lock asks for nothing, so nothing is marked as begun. A sweep cut by the usage limit waits for
// the next day's. Whether a session ran
export async function sweepOn(w: GroomWorld): Promise<boolean> {
  if (!w.lock()) return false
  try {
    const task = w.sweepTask()
    if (!task) return false
    w.groomed()
    w.begin()
    await w.session(task.prompt, 'groom')
    report(w)
    return true
  } finally {
    w.unlock()
  }
}
