// A made-up shipping world for the tests of what node keeps of the shipping (park.ts, rebase.ts, release.ts's
// appUnreleased): each step it took, in order, in w.steps; each queue.log line in w.said; what it answers from its fields,
// which a test changes before the call. Everything goes well unless a test says otherwise. The ship's own kit is Rust's
// (board-window/tests/common/shipkit.rs).
import { NO_RESET } from '../limitwait.ts'

export const FIX = '/w/pr-watch-work/fix'
export const DEV = '/w/pr-watch-work/dev'
export const SHIP = '/w/pr-watch-work/ship'
export const PARK = '/w/pr-watch-work/park'

export function shipKit() {
  const step = (s) => w.steps.push(s)
  const w = {
    fix: FIX, dev: DEV, ship: SHIP, park: PARK,
    steps: [], said: [], slept: [], tasks: [],
    holds: [],                                       // each step the ship lock was held for ({ what, next })
    moved: false,                                    // main moved since the item's base: no sha is on top of it
    rebases: [],                                     // git's rebase at each try, true when none left
    sessions: [],                                    // each session's end ({ result, limited, offline }), in order
    opts: [],                                        // each session's opts (a retry: { retry: true })
    changelog: '## Unreleased\n\n**Added**\n\n- A thing.\n\n## v1.2.3\n',
    tag: 'v1.2.3',
    heads: [],                                       // origin/main at each look, main0 when none left
    item: { name: 'First item.', slug: 'first-item' },   // what the queue folder finds by a name it matches
    matches: () => true,                             // the queue folder has an item by that name
    parked: true,                                    // the queue folder took the park
    at: {},                                          // the sha checked out in each folder
    noTree: false,                                   // the fix folder cannot be checked out
    say: (line) => w.said.push(line),
    sleep: (s) => w.slept.push(s),
    session: async (task, label, opts = {}) => {
      step(`session ${label}`)
      w.opts.push(Object.fromEntries(Object.entries(opts).filter(([k]) => k !== 'over')))   // (over is a function)
      w.tasks.push(task)
      return { result: '', answer: '/t/sessions/a.txt', limited: false, offline: false, login: false, credit: false, limitWait: NO_RESET,
        model: 'opus', ...w.sessions.shift() }       // opus: no retry unless a test says another model
    },
    hold: (doing) => {
      step('hold')
      w.holds.push(doing)
    },
    letGo: () => step('let go'),
    fetch: () => step('fetch'),
    isAncestor: (a, b) => !w.moved || b.endsWith("'") || b === 'settled',   // a rebased sha ends in '
    mergeBase: () => 'fork',
    resolve: (ref) => ref,
    head: (dir) => w.at[dir] ?? '',
    checkout: (dir, sha) => {
      step(`checkout ${dir} ${sha}`)
      w.at[dir] = sha
      return true
    },
    fixTree: (sha) => {
      step(`fix tree ${sha}`)
      if (w.noTree) return false
      w.at[FIX] = sha
      return true
    },
    rebase: (dir, sha, onto, from) => {
      step(`rebase ${dir} ${sha} onto ${onto} from ${from}`)
      const went = w.rebases.shift() ?? true
      w.at[dir] = went ? `${sha}'` : sha
      return went
    },
    conflicts: () => ['CHANGELOG.md', 'app/x.py'],
    abort: (dir) => step(`abort ${dir}`),
    shipped: (sha) => step(`shipped ${sha}`),
    mainHead: () => w.heads.shift() ?? 'main0',
    newestTag: () => w.tag,
    changelogAt: () => w.changelog,
    shippedFiles: ['dashboard/x.js'],                // the files the app ships that changed since the newest tag
    shippedSince: () => w.shippedFiles,
    subject: () => 'First item. What it does.',
    queueParked: (names, why, build) => {            // the first name that matches; each one tried is a step
      if (!w.parked) return null
      for (const name of names) {
        step(`park.py ${name} · ${why} · ${build}`)
        if (w.matches(name)) return w.item
      }
      return null
    },
    queueRetry: (title, why) => {                    // the item goes back to the top, marked; a step
      if (!w.parked) return false
      step(`retry.py ${title} · ${why}`)
      return w.matches(title)
    },
    markParked: (slug, sha) => step(`refs/parked/${slug} ${sha}`),
  }
  return w
}
