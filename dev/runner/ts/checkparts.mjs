// A check run whose failed parts get one more run, alone (the maintainer, 2026-11-03 22:40: "Rerun once", "Only name
// them"): a part that passes then is a flake, named in flaky.log; the item is neither fixed nor parked for it.
// <run>(parts, log, flag): the check on those parts, written to <log>; its exit status.
import { appendFileSync, readFileSync } from 'node:fs'

const PARTS = ['tests', 'types', 'plugin', 'readers', 'runner', 'window', 'strings']

// The parts "FAILED: tests runner" names in <text>; [] when it names none, or one that is not a part (left behind)
export function failedParts(text) {
  const line = text.split('\n').filter((l) => l.startsWith('FAILED:')).pop() ?? ''
  const names = line.replace(/^FAILED: */, '').split(/\s+/).filter(Boolean)
  return names.every((n) => PARTS.includes(n)) ? names : []
}

// Whether <parts> pass: run once; a failure reruns the parts it names, alone, into <log>.rerun. <flaky>(parts): the
// parts that failed then passed
export function runWithRerun(run, parts, log, flag, flaky) {
  if (run(parts, log, flag) === 0) return true
  const bad = parts.length === 1 ? parts : failedParts(readFileSync(log, 'utf8'))
  if (!bad.length) return false
  const again = `${log}.rerun`
  appendFileSync(log, `rerunning ${bad.join(' ')} alone (see ${again})\n`)
  if (run(bad, again, 'w') !== 0) return false
  flaky(bad)
  return true
}
