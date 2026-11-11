// The daily docs sweep (the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to
// date, images docs etc"): once a day the watchdog starts one short session in its own tmux session
// (pr-watch-docs-sweep) that reads what shipped since the last sweep (CHANGELOG.md, the releases' items) and checks the
// pages those touch; once a week every page. Each page that no longer matches the app becomes one S · docs item, its
// pictures listed for re-shooting (run-queue.sh docsweep queue, after the session, through queue-add:
// board-window/src/cmds/docsweep/); only the dev pages of DEV_PAGES are swept (the maintainer, 2026-10-27), their item in
// the tools lane; the session changes nothing itself. No release since the last sweep: no session. A session that did
// not end READY: the next sweep starts from the same release again. state/.docswept (when the last one began),
// state/.docswept-all (the last that read every page), state/docsweep.json (the dev board's Jobs table).
// Pure: the world comes in as a SweepWorld or DocsLookWorld, the real one in docsweepworld.mjs and watchworld.mjs.
import type { ControlWorld } from './control.ts'
import type { SessionEnd } from './session.ts'

export const DAY = 24 * 3600                        // seconds between two sweeps
export const WEEK = 7 * DAY                         // seconds between two sweeps of every page
export const DOCS_SWEEP = 'pr-watch-docs-sweep'     // the tmux session of the docs sweep

// The dev pages the sweep also checks (the maintainer, 2026-10-27); every other page under dev/ stays out.
// board-window/src/cmds/docsweep/item.rs holds the same list for the queue item: change both or neither
export const DEV_PAGES = ['dev/README.md', 'dev/specs/devboard.md', 'dev/specs/model-effort-tree.md', 'dev/runner/charter.md']

export type Releases = { from: string; upto: string }   // the newest release at the last sweep and now ('' none)

export type SweepWorld = {
  t: string                                         // the tools root
  repo: string                                      // the pr-watch clone
  sweptAgo(): number | null                         // seconds since the last sweep began (state/.docswept); null: never
  allAgo(): number | null                           // since the last one of every page (state/.docswept-all); null: never
  swept(all: boolean): void                         // it began now; of every page: state/.docswept-all too
  begin(): Releases                                 // docsweep begin: state/docsweep.json afresh
  queue(finished: boolean): string                  // docsweep queue: one item for the pages that drifted; what it did
  session(task: string, label: string): Promise<SessionEnd>   // one Claude session in the clone
  say(line: string): void                           // a queue.log line
}

export type DocsLookWorld = Pick<ControlWorld, 't' | 'has' | 'start' | 'say'> & {
  sweptAgo(): number | null                         // seconds since the last sweep began (state/.docswept); null: never
  held(): boolean                                   // no Claude session starts: a Pause, the health check red
}

// The pages the sweep reads, from the repo root; under dev/ only the named ones (the maintainer, 2026-10-27)
const PAGES = 'README.md; docs/ (each README.md); ' + DEV_PAGES.join(', ') + '; the tour\'s stops (dashboard/ui/tourchapters/tourchapters.js, its ' +
  'TOUR); each skill\'s step gists and its "How it works" text, where a skill has them (skills-prw/*/); the ticket ' +
  'board\'s README (plugins/ticketboard/README.md, once it is there)'

// The sweep's task: every page, or the ones the releases after <r.from> touched
export const sweepPrompt = (t: string, repo: string, all: boolean, r: Releases) => 'Once a day the pr-watch queue ' +
  'runner sweeps the docs for words and pictures that no longer match the app, and you are that short session, ' +
  `started by the runner; nobody is watching. First git -C ${repo} fetch -q origin; read everything as it is on ` +
  `origin/main (git -C ${repo} show origin/main:<path>, git -C ${repo} grep -n <words> origin/main -- <paths>). ` +
  (all ? 'This is the weekly sweep: read every page below, whatever shipped. '
    : `What shipped since the last sweep: the releases after ${r.from} up to ${r.upto}, CHANGELOG.md's sections above ` +
      `"## ${r.from}", git -C ${repo} log --oneline ${r.from}..origin/main and git -C ${repo} diff --stat ${r.from} ` +
      'origin/main. Read the pages below that those changes touch: a page about a part of the app that changed, or ' +
      'one a release changed. ') +
  `The pages: ${PAGES}. A drift is words that no longer say what the app does or shows: a button, a setting, a ` +
  'step or a name that is gone, renamed or moved; check each against the code on origin/main, never from memory. ' +
  `For each drift: ${t}/run-queue.sh docsweep drift <page> "<what it still says, a few words>" "<what is true now, a ` +
  'few words>" <the release that changed it, vX.Y.Z>; <page> is the path of the file that holds the words, from ' +
  'the repo root. A picture that shows an old look while its page\'s words still match: ' +
  `${t}/run-queue.sh docsweep picture <page> <the picture's path from the repo root> <vX.Y.Z>; the pictures of a ` +
  "page with a drift are listed by themselves. Skip what a queued item (${t}/queue/app/*.item) already fixes. Change nothing " +
  'yourself: never edit a file, commit, push or queue; the runner queues one item per page from what you found, ' +
  'after you end. Never end your reply while something of yours runs. End with exactly one last line: READY docs, ' +
  'or FAILED docs · <why>.'

// Once a day (or at once with `now`): the docs sweep. True when it ran
export async function docsDay(w: SweepWorld, now = false): Promise<boolean> {
  const ago = w.sweptAgo()
  if (!now && ago !== null && ago < DAY) return false
  const allAgo = w.allAgo()
  const weekly = allAgo === null || allAgo >= WEEK
  w.swept(weekly)                                   // first: a session that dies is not run again for a day
  const r = w.begin()
  const all = weekly || !r.from                     // no last sweep to start from: every page
  if (!all && r.from === r.upto) {
    w.say(`docs sweep: nothing released since ${r.from}`)
    return true
  }
  w.say(all ? 'docs sweep: the weekly read of every page' : `docs sweep: the pages the releases after ${r.from} touched`)
  const end = await w.session(sweepPrompt(w.t, w.repo, all, r), 'docsweep')
  w.say(`docs sweep: ${w.queue(end.result.startsWith('READY'))}`)   // what it found is queued, finished or not
  return true
}

// The watchdog's look at the docs sweep (or `docsweep start` with `now = true`): starts it in its own tmux session when
// a day went by and nothing holds it
export function docsLook(w: DocsLookWorld, now = false): boolean {
  if (w.has(DOCS_SWEEP)) return false
  if (!now && (w.held() || (w.sweptAgo() ?? DAY) < DAY)) return false
  w.start(DOCS_SWEEP, `${w.t}/run-queue.sh docsweep run${now ? ' --now' : ''}`)
  w.say(`watchdog: started ${DOCS_SWEEP}`)
  return true
}
