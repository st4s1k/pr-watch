// An item out of the queue, read and written for real (parkitem.ts decides): <path> the park folder's WORK.md, its
// dev/tests-work.md beside it, the item's text in <parked>/<slug>.item. shipworld.mjs calls it for park.ts.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, relative, resolve } from 'node:path'
import { parkItem as decide } from './parkitem.ts'

const readText = (path) => {
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return ''
  }
}

// The item <subject> names moved: { name, slug }; null when none matches (<anyway>: <subject> itself goes under
// Waiting for the maintainer and nothing leaves the queue) or WORK.md has no Waiting list
export function parkItem(path, subject, why, build, parked, anyway = false) {
  const testsPath = join(dirname(resolve(path)), 'dev', 'tests-work.md')   // the tests runner's queue
  const done = decide({ work: readFileSync(path, 'utf8'), tests: existsSync(testsPath) ? readText(testsPath) : '',
    subject, why, build, anyway, now: new Date(),
    parked: relative(dirname(dirname(resolve(parked))), resolve(parked)) })   // dev/parked: as seen from the clone
  if (!done) return null
  if (done.item) {
    mkdirSync(parked, { recursive: true })
    writeFileSync(join(parked, done.slug + '.item'), done.item)
  }
  if (done.tests) writeFileSync(testsPath, done.tests)
  writeFileSync(path, done.work)
  return { name: done.name, slug: done.slug }
}
