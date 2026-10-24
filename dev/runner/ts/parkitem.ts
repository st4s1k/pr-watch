// An item taken out of the queue and listed under "Waiting for the maintainer", so the runner goes on with the next one
// (park.ts parks a build; this is its item's part, it was runner/park.py). The item is the queue item whose bold title
// starts <subject> (a build's commit subject starts with its item's title) or that <subject> starts, in the tests
// runner's queue (dev/tests-work.md beside WORK.md) first, then WORK.md's. Its text goes to <parked dir>/<slug>.item, in
// the inbox's format: moving that file into inbox/ (with a position) puts it back. <anyway>: no item matching is no
// failure: <subject> itself goes under Waiting for the maintainer and nothing leaves the queue (a build whose item left
// the queue meanwhile, kept at refs/parked). Pure: parkitem.mjs reads and writes the files.
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { MARK, read, readable, write, type Block, type Lane } from './queuefile.ts'

export type Parking = {
  work: string                                      // WORK.md's text
  tests: string                                     // dev/tests-work.md's beside it, '' when none
  subject: string
  why: string
  build: string                                     // its build's short sha, '-' for none
  parked: string                                    // the parked folder as shown from the clone: dev/parked
  anyway: boolean
  now: Date
}

// What parking it writes: the item's title and slug, its text for <parked>/<slug>.item ('' when no item left the
// queue), WORK.md's new text, and the tests file's ('' when it stays as it was); null when no item matches (and not
// <anyway>), or WORK.md has no Waiting list followed by another
export type Parked = { name: string; slug: string; item: string; work: string; tests: string }

const WAITING = '## Waiting for the maintainer\n'

const bare = (title: string) => title.replace(/\.+$/, '')

// The list <lane> of <whole> and the item <subject> names in it, or null: the item whose whole title it is (its full stop
// or not: the board's Park gives the title as shown), else the first that starts so
function named(whole: string, lane: Lane, subject: string) {
  const list = read(whole, lane)
  const block = list.items.find((b) => readable(b) !== '' && bare(readable(b)) === bare(subject)) ?? list.items.find((b) => {
    const t = readable(b)
    return t !== '' && (subject.startsWith(t) || t.startsWith(subject))
  })
  return block ? { ...list, block } : null
}

export function parkItem(p: Parking): Parked | null {
  let found: (ReturnType<typeof named> & {}) | null = null
  let inTests = false
  if (p.tests.includes(MARK.queue)) {               // its own file first: a copy left in the Bugs goes by removal
    found = named(p.tests, 'queue', p.subject)
    inTests = found !== null
  }
  for (const lane of ['queue', 'bugs'] as const) {   // the item, in the Queue or the Bugs
    if (found) break
    if (p.work.includes(MARK[lane])) found = named(p.work, lane, p.subject)
  }
  if (!found && !p.anyway) return null
  const name = found ? readable(found.block) : p.subject
  const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 48).replace(/-+$/, '')
  let work = p.work
  let tests = ''
  let item = ''
  if (found) {
    const body: Block = [found.block[0]!.replace(/^\d+\. /, ''), ...found.block.slice(1)]
    while (body.length && !body.at(-1)!.trim()) body.pop()
    item = body.join('\n') + '\n'
    const kept = write(found.head, found.intro, found.items.filter((b) => b !== found!.block), found.tail)
    if (inTests) tests = kept                       // its own file; WORK.md only gets the Waiting entry below
    else work = kept
  }
  const where = p.build !== '-' ? `its build is \`refs/parked/${slug}\` (${p.build})` : 'nothing was built'
  const inbox = p.parked.split('/').slice(0, -1).concat('inbox', ...(inTests ? ['tests'] : [])).join('/')
  const its = found
    ? `Its text: \`${p.parked}/${slug}.item\` (into \`${inbox}/\` with a position puts it back).`
    : 'No queue item had this title any more: nothing left the queue.'
  const entry = `- **${name}** Parked by the queue runner on ${ymdhm(p.now)}: ${p.why}; ${where}. ${its}`
  const cut = work.indexOf(WAITING)
  if (cut < 0) return null
  const rest = work.slice(cut + WAITING.length)
  const end = rest.indexOf('\n## ')
  if (end < 0) return null
  let waiting = rest.slice(0, end + 1).replace(/^\n*Nothing\.\n/, '\n')
  waiting = (waiting.replace(/\n+$/, '') + '\n' + entry + '\n\n').replace(/^\n+/, '\n')
  return { name, slug, item, work: work.slice(0, cut) + WAITING + waiting + rest.slice(end + 1), tests }
}
