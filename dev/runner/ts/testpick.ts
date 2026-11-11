// What the tests job runs on a release (the maintainer, 2026-10-13: "yes" to "test only what changed on each release
// with the full suite nightly"). The night's run: the whole workspace, once a night, from 02:00 (the first look after
// it: on a new release, or on the newest one when none came). Else the crates the files changed since the last release
// tested belong to, and the crates that depend on them, by `cargo nextest run -p`. Pure: the checkout's git and
// `cargo metadata` come in as a PickWorld, the real one in pickworld.mjs.

export type RunKind = 'changed' | 'nightly'
export const NIGHT_HOUR = 2                         // the night's run is due from 02:00

// A workspace package: its name, its folder from the workspace root, whether it has a lib (doctests), its dependencies' names
export type Pkg = { name: string; dir: string; lib: boolean; deps: string[] }

export type PickWorld = {
  changedSince(from: string, sha: string): string[] | null   // git diff --name-only <from>..<sha>; null: git could not
  packages(): Pkg[] | null                          // cargo metadata's workspace packages; null: it could not
}

// One run: its kind, the crates it takes (null: the whole workspace; [] with changed: no test covers the files) and
// what the tests job says of it in queue.log ("tests vX: <said>, beside the builds")
export type Plan = { kind: RunKind; packages: string[] | null; said: string }

// The last 02:00 at or before <now>
export function lastNight(now: Date): Date {
  const at = new Date(now.getFullYear(), now.getMonth(), now.getDate(), NIGHT_HOUR)
  if (at > now) at.setDate(at.getDate() - 1)
  return at
}

// The night's run is due: none ran since the last 02:00 (none ever: due)
export const nightDue = (now: Date, ran: Date | null) => !ran || ran < lastNight(now)

// Paths outside crates/ that the prw crate's tests read (grepped 2026-11-07), each with the tests that read it
const PRW_READS = [
  'skills-prw/',                                    // writing_tells, skills, session_surface, python_gone
  'dashboard/',                                     // serve, settings_look, page_rules, controls, switch_app, confirm_dangerous
  'bin/release.sh', 'bin/build-app.sh',             // release_cut, switch_app, python_gone
  'docs/', '.github/', 'README.md',                 // python_gone: no document names a deleted file
  'dev/notes/controls-list.md',                     // controls
]
const PRW_DIR = 'crates/prw'
const readByPrw = (file: string) => PRW_READS.some((r) => (r.endsWith('/') ? file.startsWith(r) : file === r))

// The crates <files> touch and the crates that depend on them, sorted; null: the whole workspace (the root Cargo.toml or
// Cargo.lock changed, a file under crates/ is in no package, or the packages are not known). Files outside crates/ add none, but those in PRW_READS add prw
export function cratesOf(files: string[], pkgs: Pkg[] | null): string[] | null {
  if (!pkgs) return null
  const hit = new Set<string>()
  for (const file of files) {
    if (file === 'Cargo.toml' || file === 'Cargo.lock') return null
    const path = readByPrw(file) ? PRW_DIR : file
    if (!path.startsWith('crates/')) continue
    const owner = pkgs.find((p) => path === p.dir || path.startsWith(p.dir + '/'))
    if (!owner) return null
    hit.add(owner.name)
  }
  for (let grew = true; grew;) {                    // the dependents, as far as they go
    grew = false
    for (const p of pkgs) {
      if (!hit.has(p.name) && p.deps.some((d) => hit.has(d))) hit.add(p.name), grew = true
    }
  }
  return [...hit].sort((a, b) => a.localeCompare(b))
}

// The run of <sha>: the night's when it is due or nothing was tested yet (no release to diff against), else the crates
// of the files changed since <since>
export function planRun(w: PickWorld, sha: string, since: string, night: boolean): Plan {
  if (night || !since) return { kind: 'nightly', packages: null, said: "the full suite, the night's run" }
  const files = w.changedSince(since, sha)
  const head = "the changed files' tests"
  if (!files) return { kind: 'changed', packages: null, said: `${head} (git could not tell what changed since ${since}: the whole workspace)` }
  const packages = cratesOf(files, w.packages())
  const count = `${files.length} file${files.length === 1 ? '' : 's'} since ${since}`
  const which = packages === null ? 'the whole workspace' : packages.join(' ')
  return { kind: 'changed', packages, said: `${head} (${count}${packages?.length === 0 ? '' : ': ' + which})` }
}
