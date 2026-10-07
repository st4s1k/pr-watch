// The daily groom session (the maintainer, 2026-10-07: "you can even groom the queue"; then "once a week is too
// slow", and "ok" to once a day): once a day the feature runner starts one short session that drops what it proves
// shipped or duplicated in the Queue, the Bugs, Waiting for the maintainer and the tools' queue, and asks the
// maintainer about the rest (runner/groom.py drop and ask; state/groom.json, the dev board's Waiting on the side). Its
// removals reach WORK.md through the inbox; the tools' work.md it changed is committed here. Pure: the runner's world
// comes in as a GroomWorld, the real one in groomworld.mjs.
import type { SessionEnd } from './session.ts'

export const DAY = 24 * 3600                        // seconds between two groom sessions

export type GroomWorld = {
  t: string                                         // the tools root
  repo: string                                      // ~/Workspace/pr-watch
  lane: string                                      // '' the feature runner, bugs or tools
  groomedAgo(): number | null                       // seconds since the last groom began (state/.groomed); null: never
  groomed(): void                                   // state/.groomed: it began now
  begin(): void                                     // groom.py begin: state/groom.json afresh
  summary(): string                                 // groom.py summary: what the session did, in one line
  session(task: string, label: string): Promise<SessionEnd>   // one Claude session in ~/Workspace/pr-watch
  commitWork(): void                                // the tools' work.md committed when the session changed it
  say(line: string): void                           // a queue.log line
}

// The groom session's task
export const groomPrompt = (t: string, repo: string) => 'Once a day the pr-watch queue runner grooms its lists, and ' +
  'you are that short session, started by the runner; nobody is watching. The lists: WORK.md\'s "## Queue (in ' +
  'order)", "## Bugs (in order)" and "## Waiting for the maintainer" on origin/main (git -C ' + repo + ' fetch -q ' +
  `origin, then git -C ${repo} show origin/main:WORK.md), the inbox's pending items (${t}/inbox/*.item, ` +
  `${t}/inbox/bugs/*.item), and the dev tools' own queue (${t}/work.md, its "## Queue (in order)"). For each item ` +
  'decide: shipped (what it asks is on main already: its code and tests, CHANGELOG.md, a release; git -C ' + repo +
  ` log --oneline -300, grep the code; a tools item: git -C ${t} log and the files in ${t}), duplicated (another ` +
  "item in any of these lists asks the same; keep the one with the maintainer's words or the fuller spec), or " +
  `neither. Drop only what you prove: ${t}/runner/groom.py drop <queue|bugs|waiting|tools> "<title start>" "<the ` +
  'proof in a few words: the commit, the release or the other item>". What you suspect and cannot prove: ' +
  `${t}/runner/groom.py ask <list> "<title start>" "<why, in a few words>"; the maintainer answers it. Leave ` +
  "everything else as it is: never reorder (the runner does, by the rule), never change an item's words, never " +
  'touch code, commit or push. Never end your reply while something of yours runs. End with exactly one last line: ' +
  'READY groom, or FAILED groom · <why>.'

// Once a day, the feature runner only: the groom session. True when it ran
export async function groomDay(w: GroomWorld): Promise<boolean> {
  if (w.lane) return false                          // the bug runner and the tools runner never groom
  const ago = w.groomedAgo()
  if (ago !== null && ago < DAY) return false
  w.groomed()                                       // first: a session that dies is not run again for a day
  w.begin()
  w.say('groom: the daily look for what shipped or is there twice')
  await w.session(groomPrompt(w.t, w.repo), 'groom')
  w.say(`groom: ${w.summary()}`)
  w.commitWork()
  return true
}
