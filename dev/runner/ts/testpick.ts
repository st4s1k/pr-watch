// What the tests job runs on a release (the maintainer, 2026-10-13: "yes" to "test only what changed on each release
// with the full suite nightly" and "the picture test nightly only"). The night's run: the full suite, once a night,
// from 02:00 (the first look after it: on a new release, or on the newest one when none came). Else the tests of the
// files changed since the last release tested, as PR Watch's tests/changed.py maps them (ALL: a file maps to no test,
// so every test), test_pages.Pictures left out (the README pictures, 159 s: the night's run has them). Pure: the
// checkout's git, tests/changed.py and test files come in as a PickWorld, the real one in testsworld.mjs.

export type RunKind = 'changed' | 'nightly'
export const NIGHT_HOUR = 2                         // the night's run is due from 02:00
const ALL = 'ALL'                                   // tests/changed.py: a changed file maps to no test
const PAGES = 'test_pages'
const PICTURES = 'test_pages.Pictures'              // nightly only

export type PickWorld = {
  changedSince(from: string, sha: string): string[] | null   // git diff --name-only <from>..<sha>; null: git could not
  covering(files: string[]): string[]               // tests/changed.py's names for those files; [ALL] when it failed
  everyTest(): string[]                             // each test module: tests/test_*.py, bin/<f>/tests/test_*.py
  pageClasses(): string[]                           // test_pages's test classes
}

// One run: its kind, the tests it names ([] with nightly: all of them; [] with changed: no test covers the files) and
// what the tests job says of it in queue.log ("tests vX: <said>, beside the builds")
export type Plan = { kind: RunKind; tests: string[]; said: string }

// The last 02:00 at or before <now>
export function lastNight(now: Date): Date {
  const at = new Date(now.getFullYear(), now.getMonth(), now.getDate(), NIGHT_HOUR)
  if (at > now) at.setDate(at.getDate() - 1)
  return at
}

// The night's run is due: none ran since the last 02:00 (none ever: due)
export const nightDue = (now: Date, ran: Date | null) => !ran || ran < lastNight(now)

// A test name's module: test_x of test_x.A.test_a, errors.tests.test_y of a feature's own
const moduleOf = (name: string) => {
  const parts = name.split('.')
  return parts[1] === 'tests' ? parts.slice(0, 3).join('.') : parts[0]!
}

// The names a release's run takes: <mapped>, tests/changed.py's lines (ALL: <every>, each test module); a test file
// the release deleted left out (its name would fail to load and be queued as a bug); test_pages named by its classes,
// Pictures left out (none read: test_pages whole, so nothing is skipped by mistake); [] when no test covers the files
export function releaseTests(mapped: string[], every: string[], pages: string[]): string[] {
  const known = new Set(every)
  const names = (mapped.includes(ALL) ? every : mapped).filter((n) => !known.size || known.has(moduleOf(n)))
  const others = pages.filter((c) => `${PAGES}.${c}` !== PICTURES).map((c) => `${PAGES}.${c}`)
  return [...new Set(names.flatMap((n) => (n === PAGES && others.length ? others : [n])))]
    .filter((n) => n !== PICTURES && !n.startsWith(PICTURES + '.'))
}

const EVERY = 'every test but the pictures'

// The run of <sha>: the night's when it is due or nothing was tested yet (no release to diff against), else the tests
// of the files changed since <since>
export function planRun(w: PickWorld, sha: string, since: string, night: boolean): Plan {
  if (night || !since) return { kind: 'nightly', tests: [], said: "the full suite, the night's run" }
  const files = w.changedSince(since, sha)
  const head = "the changed files' tests"
  if (!files) {
    return { kind: 'changed', tests: releaseTests([ALL], w.everyTest(), w.pageClasses()),
      said: `${head} (git could not tell what changed since ${since}: ${EVERY})` }
  }
  const mapped = files.length ? w.covering(files) : []
  const all = mapped.includes(ALL)
  const pages = mapped.includes(PAGES) || all ? w.pageClasses() : []
  const tests = releaseTests(mapped, w.everyTest(), pages)
  const count = `${files.length} file${files.length === 1 ? '' : 's'} since ${since}`
  return { kind: 'changed', tests, said: `${head} (${count}${all ? `, one maps to no test: ${EVERY}` : ''})` }
}
