// Applies a queue item's docs at push time, in a worktree (it was runner/ship.py; build sessions run it):
//     run-queue.sh ship-docs <worktree> [--changelog FILE] [--remove "Item title."] [--in-progress TEXT]
// --changelog  inserts FILE's section at the top of CHANGELOG.md (after the intro); refuses, writing nothing, when the
//              section or CHANGELOG.md's release sections have a line that is not a tagged bullet (ReleaseNotes test),
//              or the section has a sentence over 25 words (writingcheck.ts); refuses, writing nothing, from the tests
//              runner's or the tools runner's folder: that work adds no section and waits for the next app release
// --remove     drops the item whose bold title is exactly that, from the Bugs, the Queue or Waiting for the maintainer,
//              and renumbers that list (queuefile.remove; on 2026-10-08 a bug runner's item was in the Bugs, not read
//              here); a title in the tests runner's queue, dev/tests-work.md, is taken from there, else from WORK.md;
//              refuses, writing nothing, when no item has that title in either
// --in-progress sets only this runner's own line of "## In progress" to TEXT: "Next bug: TEXT" from
//              ../pr-watch-work/bugs (the bug runner's build folder), "Next: TEXT" from any other; the other line and the
//              rest stay (nextline.ts)
// Each run refuses, writing nothing, a build that adds `cursor: pointer` under dashboard/ (dashboard/vendor/ aside),
// and names its lines: a plain control has the arrow, as in a Mac app (handcheck.ts); and a build whose tests/looks/
// picture shows a real word (a team's ticket key, a listed word, a login or name from PR Watch's authors.json), naming
// the word and its half (namecheck.ts). Pure: the build folder comes in as a ShipDocsWorld, the real one in
// shipdocsworld.mjs.
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import type { Added } from './builddiff.ts'
import { handRefusal, PAGES } from './handcheck.ts'
import { nameRefusal } from './namecheck.ts'
import { lastName, setNext, trimSlashes } from './nextline.ts'
import { find, NotApplied, remove } from './queuefile.ts'
import type { Shown } from '../../pictures/realwords.ts'
import { CHECK, writingRefusal, type Ran } from './writingcheck.ts'

export type ShipDocsWorld = {
  tools: string                                     // the tools root, named in the refusals
  folder: string                                    // the build folder, absolute: whose runner ships (nextline.ts)
  read(path: string): string                        // a file's text; none: an error
  isFile(path: string): boolean
  write(path: string, text: string): void
  added(paths: string[]): Added[]                   // the lines the build adds under these paths (builddiff.mjs)
  pictures(): string[]                              // its side-by-side pictures: new or changed tests/looks/*.png, real PNGs
  shows(picture: string): Shown[]                   // the real words a picture shows (realwords.check), Failed when unread
  writing(check: string, section: string): Ran      // the writing-std check run on the section file
  inQueue?(title: string): boolean
}

const QUIET = ['testfix', 'testfix-fix', 'tools']   // build folders of the tests runner (world.mjs LANES) and the tools runner
const TAGGED = /^[-*] \*\*(Added|Changed|Fixed)\*\* /
export const FORMAT = `ship-docs: under its "### <title>" a changelog section has only bullets that start with a tag, and their
wrapped lines indented (the rule of tests/test_update.py ReleaseNotes; What's new shows the tag, release.sh bumps a
minor on Added). For example:

### The review line, in one place
- **Added** A "Review line" panel above Repos: the review running now, then the PRs in the order they
  start, each with why it is there.
- **Fixed** A PR in line kept no way to move up.

Not allowed: a plain paragraph, a bullet without a tag, a "#### " heading. These lines break it:
  `

// The lines that break the rule: in a bare section (everywhere), or under "## Unreleased" and "## vX.Y.Z"
export function untagged(text: string, everywhere = true): string[] {
  const found: string[] = []
  let release = everywhere
  for (const line of splitLines(text)) {
    if (line.startsWith('## ')) release = everywhere || /^## (Unreleased|v\d+\.\d+\.\d+)\b/.test(line)
    else if (release && line.trim() && !/^\s/.test(line) && !line.startsWith('### ') && !TAGGED.test(line)) found.push(line)
  }
  return found
}

// CHANGELOG.md with the section in: before releases (<dated>) one "## <date> · <title>" per change at the top; since,
// "### <title>" under "## Unreleased"
export function withSection(text: string, section: string, dated: boolean): string {
  let at = text.indexOf('\n## ') + 1
  if (at === 0) throw new Error('CHANGELOG.md has no "## " section')
  if (dated) return text.slice(0, at) + section + '\n\n' + text.slice(at)
  section = section.replace(/^## Unreleased\s*\n+/, '').replace(/^## (?:\d{4}-\d\d-\d\d · )?/, '### ')
  if (!text.slice(at).startsWith('## Unreleased\n')) text = text.slice(0, at) + '## Unreleased\n\n' + text.slice(at)
  at = text.indexOf('## Unreleased\n', at) + '## Unreleased\n\n'.length
  return text.slice(0, at) + section + '\n\n' + text.slice(at)
}

// The run: '' when it went, else what it refuses (all at once, so one fix and one rerun), exit status 1.
// <args>: the options after the worktree, in pairs
export function shipDocs(w: ShipDocsWorld, wt: string, args: string[]): string {
  const opts = new Map<string, string>()
  for (let i = 0; i + 1 < args.length; i += 2) opts.set(args[i]!, args[i + 1]!)
  const pictures = w.pictures()
  const refused = [handRefusal(w.added([PAGES])), nameRefusal(pictures, w.shows, w.tools)]   // the hand cursor, copied
  const workPath = `${wt}/WORK.md`                                                          // from a mockup; real names
  let work = opts.has('--remove') || opts.has('--in-progress') ? w.read(workPath) : null
  let tests: string | null = null
  let removedWork = false
  const testsPath = `${wt}/dev/tests-work.md`       // the tests runner's queue: its items are not in WORK.md
  const title = opts.get('--remove')
  if (title !== undefined) {
    if (w.isFile(testsPath) && find(w.read(testsPath), title, true)) {
      tests = w.read(testsPath)                      // the tests runner's own file first: a copy left in the Bugs goes by removal
    }
    try {
      if (tests === null) {
        work = remove(work!, [title], true)
        removedWork = true
      } else tests = remove(tests, [title], true)
    } catch (e) {                                    // no item, or more than one, has that title
      if (!(e instanceof NotApplied)) throw e
      if (!w.inQueue?.(title)) {
        refused.push(`ship-docs --remove: ${e.message} (in WORK.md's Bugs, Queue and Waiting, or dev/tests-work.md's Queue); ` +
          'nothing was written')
      }
    }
  }
  const sectionFile = opts.get('--changelog')
  let section = ''
  if (sectionFile !== undefined && QUIET.includes(lastName(w.folder))) {
    refused.push('ship-docs: a tests or tools build adds no CHANGELOG section: it waits for the next app release (nothing was written)')
  } else if (sectionFile !== undefined) {
    section = w.read(sectionFile).trim()
    const bad = untagged(section)
    refused.push(bad.length ? FORMAT + bad.join('\n  ') : null)
    const check = `${trimSlashes(wt)}/${CHECK}`
    refused.push(writingRefusal(check, w.isFile(check) ? w.writing(check, sectionFile) : null))   // a sentence over 25 words
  }
  const told = refused.filter((r): r is string => !!r)
  if (told.length) return told.join('\n\n')
  if (sectionFile !== undefined) {
    const path = `${wt}/CHANGELOG.md`
    const text = withSection(w.read(path), section, opts.has('--dated'))
    const bad = untagged(text, false)                // also lines written into CHANGELOG.md by hand
    if (bad.length) return FORMAT + bad.join('\n  ') + '\n(already in CHANGELOG.md: fix them there; nothing was written)'
    w.write(path, text)
  }
  if (tests !== null) w.write(testsPath, tests)
  if (work !== null && (removedWork || opts.has('--in-progress'))) {
    const next = opts.get('--in-progress')
    if (next !== undefined) work = setNext(work, w.folder, next)
    w.write(workPath, work)
  }
  return ''
}
