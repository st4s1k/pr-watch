// A made-up shipping world for the tests of runner/ts/ship.ts and the parts it calls (syntax, docs, release, rebase,
// push, park): each step it took, in order, in w.steps; each queue.log line in w.said; what it answers from its fields,
// which a test changes before the call. Everything goes well unless a test says otherwise.
import { NO_RESET } from '../limitwait.ts'
import { asked } from './mackit.mjs'

export const FIX = '/w/pr-watch-work/fix'
export const DEV = '/w/pr-watch-work/dev'
export const SHIP = '/w/pr-watch-work/ship'
export const PARK = '/w/pr-watch-work/park'

export function shipKit() {
  const step = (s) => w.steps.push(s)
  const w = {
    fix: FIX, dev: DEV, ship: SHIP, park: PARK,
    steps: [], said: [], slept: [], tasks: [], written: {},
    holds: [],                                       // each step the ship lock was held for ({ what, then })
    files: {},                                       // sha → { path: text }; a path with null: the item removed it
    tests: {},
    slow: {},                                        // path → how many of its parses time out
    moved: false,                                    // main moved since the item's base: no sha is on top of it
    rebases: [],                                     // git's rebase at each try, true when none left
    sessions: [],                                    // each session's end ({ result, limited, offline }), in order
    opts: [],                                        // each session's opts (a retry: { retry: true })
    pushes: [],                                      // each push, true when none left
    changelog: '## Unreleased\n\n**Added**\n\n- A thing.\n\n## v1.2.3\n',
    tag: 'v1.2.3',
    now: 1_800_000_000,                              // the clock, seconds since 1970
    tagTime: 0,                                      // when the newest tag was cut (long ago unless a test says)
    cuts: [],                                        // each cut's outcome, true when none left
    heads: [],                                       // origin/main at each look, main0 when none left
    base: [],                                        // the item's base commits ({ sha, subject })
    queues: {},                                      // sha → the queue folder's items as of that commit (shipeach.ts)
    item: { name: 'First item.', slug: 'first-item' },   // what the queue folder finds by a name it matches
    matches: () => true,                             // the queue folder has an item by that name
    parked: true,                                    // the queue folder took the park
    at: {},                                          // the sha checked out in each folder
    noTree: false,                                   // the fix folder cannot be checked out
    macs: [],                                        // the ticket sessions that wait for the Mac at each look (mackit.mjs)
    macWaits: () => asked(w.macs),
    bugs: 0,                                         // the items in the Bugs queue now
    bugsQueued: () => w.bugs,
    flightRecord: null,                              // the in-flight record (shipmark.ts): { titles, sha, pushed }
    flight: () => w.flightRecord,
    setFlight: (record) => {
      w.flightRecord = record
    },
    say: (line) => w.said.push(line),
    sleep: (s) => w.slept.push(s),
    session: async (task, label, opts = {}) => {
      step(`session ${label}`)
      w.opts.push(opts)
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
    changed: (sha) => Object.keys(w.files[sha] ?? {}),
    fileAt: (sha, path) => w.files[sha]?.[path] ?? null,
    parse: (parser, path, text) => {
      step(`parse ${parser} ${path}`)
      if (w.slow[path] > 0) {
        w.slow[path]--
        return { ok: false, said: '', timedOut: true }
      }
      return text.includes('BROKEN') ? { ok: false, said: `${path}: invalid syntax\n`, timedOut: false }
        : { ok: true, said: '', timedOut: false }
    },
    syntaxLog: (sha) => `/t/sessions/syntax-${sha.slice(0, 7)}.log`,
    testDocs: () => {                                // fails when a file at the fix folder's sha says TOO LONG
      step(`test_docs at ${w.at[FIX]}`)
      return !Object.values(w.files[w.at[FIX]] ?? {}).some((text) => text?.includes('TOO LONG'))
    },
    failingTests: [],                                // the tests an item's run finds failing (shipeach.ts)
    itemTests: (tests, log) => {
      step(`item tests ${tests.join(' ')} · ${log}`)
      return tests.filter((t) => w.failingTests.includes(t))
    },
    itemsLog: (sha) => `/t/sessions/items-${sha.slice(0, 7)}.log`,
    changedTests: (sha) => w.tests[sha] ? (w.noTree ? null : w.tests[sha]) : [],
    testsLog: (sha) => `/t/sessions/tests-${sha.slice(0, 7)}.log`,
    cargoFailing: [],                                // the cargo steps failing on a rust/ commit (cargo.ts)
    cargo: (sha, log) => {
      step(`cargo ${sha} · ${log}`)
      return w.cargoFailing
    },
    cargoLog: (sha) => `/t/sessions/cargo-${sha.slice(0, 7)}.log`,
    systemsResult: { windows: 'success', linux: 'success', macos: 'success' },   // each system's run on the copy (systems.ts)
    systems: (sha, log) => {
      step(`systems ${sha} · ${log}`)
      return w.systemsResult
    },
    systemsLog: (sha) => `/t/sessions/systems-${sha.slice(0, 7)}.log`,
    docsLog: (sha) => `/t/sessions/docs-${sha.slice(0, 7)}.log`,
    write: (path, text) => {
      w.written[path] = text
    },
    lane: '',                                        // the feature runner's; bugs and testfix to try the others
    shipTree: () => step('ship tree'),
    push: (sha) => {
      step(`push ${sha}`)
      return w.pushes.shift() ?? true
    },
    shipped: (sha) => step(`shipped ${sha}`),
    mainHead: () => w.heads.shift() ?? 'main0',
    newestTag: () => w.tag,
    seconds: () => w.now,
    tagAt: () => w.tagTime,
    changelogAt: () => w.changelog,
    shippedFiles: ['dashboard/x.js'],                // the files the app ships that changed since the newest tag
    shippedSince: () => w.shippedFiles,
    kind: '',                                        // state/.release-kind: '', minor or patch
    kindLeft: () => w.kind,
    keepKind: (kind) => {
      w.kind = kind
    },
    cut: (version, sha) => {
      step(`cut ${version} at ${sha}`)
      return w.cuts.shift() ?? true
    },
    keepFailed: (version) => {
      step(`keep the log of ${version}`)
      return `/t/sessions/release-${version}-failed-1146.log`
    },
    subject: () => 'First item. What it does.',
    baseCommits: () => w.base,
    queueAt: (sha) => w.queues[sha] ?? [],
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
