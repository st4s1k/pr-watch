// A tests runner batch checked commit by commit before its push (the maintainer, 2026-10-24: one session fixes up to 5
// items, each its own commit): each commit's item's tests run once at the batch's head; a commit whose tests still fail
// is dropped from the push (the commits after it replayed without it) and its item parks alone; the rest push and leave
// the queue together; the commits kept are tested again once those are dropped. A batch of one (fewer than 2 commits named
// by an item), and the other lanes, go as they are. A commit no item names, or a batch that cannot be checked out, parks
// the whole batch. A drop that does not rebase, or a kept commit that fails after it, pushes nothing and parks only that
// fix (2026-10-25: one failing fix parked four): the other items stay in the queue and build again. Pure: the runner's world comes in as an EachWorld,
// the real one in shipworld.mjs.
import { KEPT, type ParkWorld } from './park.ts'
import type { PushWorld } from './push.ts'
import type { CheckWorld } from './syntax.ts'
import { flaky, testsOf, textOf } from './testbatch.ts'

export type EachWorld = Pick<PushWorld, 'lane' | 'fix' | 'fixTree' | 'rebase' | 'head' | 'abort'> &
  Pick<ParkWorld, 'baseCommits'> & Pick<CheckWorld, 'fileAt'> & {
  itemTests(tests: string[], log: string): string[] | null   // the tests that still fail in the fix folder; null: none ran
  itemsLog(sha: string): string                     // where that run's output goes
  queueAt?(sha: string): string
}

const relative = (path: string) => path.replace(/^\/(Users|home)\/[^/]+/, '~')   // no home folder in a note (the strings check)

export type Park = { sha: string; title: string; why: string }
export type Each = { sha: string; parks: Park[]; shipped?: string[] }   // what to push ('': nothing) and the items to park

export function shipEach(w: EachWorld, sha: string): Each {
  const same = { sha, parks: [] }
  if (w.lane !== 'testfix') return same
  const all = w.baseCommits(sha).filter((c) => !KEPT.some((k) => c.subject.startsWith(k)))
  if (all.length < 2) return same
  const queue = w.queueAt?.(`${all[0]!.sha}^`) || w.fileAt(`${all[0]!.sha}^`, 'dev/tests-work.md') || ''   // the queue as the batch's build started
  const batch = all.map((c) => ({ ...c, text: textOf(queue, c.subject) }))
  if (batch.filter((c) => c.text).length < 2) return same   // one item, whatever its commits: as it always went
  const wholeBatch = (why: string): Each => ({ sha: '', parks: batch.map((c) => ({ sha: c.sha, title: c.subject, why })) })
  const only = (p: Park, why: string): Each => ({ sha: '', parks: [{ ...p, why }] })   // it parks alone: the others stay queued
  const missing = batch.find((c) => !c.text)
  if (missing) return wholeBatch(`no item of the queue names the commit "${missing.subject}": its tests cannot be run`)
  if (!w.fixTree(sha)) return wholeBatch('the batch could not be checked out to run its tests')
  const failing = (commits: typeof batch): Park[] => commits.flatMap((c) => {   // run in the fix folder, as it is now
    const tests = testsOf(c.text)
    if (!tests.length || flaky(c.text)) return []   // nothing to run, or a pass proves nothing
    const log = w.itemsLog(c.sha)
    const still = w.itemTests(tests, log) ?? tests
    return still.length ? [{ sha: c.sha, title: c.subject, why: `its tests still fail at the batch's head: ${still.join(', ')}; log ${relative(log)}` }] : []
  })
  const bad = failing(batch)
  if (!bad.length) return { sha, parks: [], shipped: batch.map((c) => c.subject) }
  let top = sha
  for (const p of [...bad].reverse()) {             // the last first: the shas before it stay what they are
    if (!w.rebase(w.fix, top, `${p.sha}^`, p.sha)) {
      w.abort(w.fix)
      return only(p, 'its tests still fail and the commit could not be dropped from the batch')
    }
    top = w.head(w.fix)
  }
  const left = batch.filter((c) => !bad.some((p) => p.sha === c.sha))
  const again = failing(left)                       // the commits after a dropped one were replayed: their tests again
  if (again.length) return only(again[0]!, `its tests fail once ${bad[0]!.title} is dropped`)
  return { sha: left.length ? top : '', parks: bad, shipped: left.map((c) => c.subject) }
}
