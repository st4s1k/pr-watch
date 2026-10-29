// Each In flight card's own cost: what its build session cost on its own, the same figure queue.log prints for
// that session (run-queue.sh usage --session, by its session id). A build that runs: its session's cost so far (cost.ts, by its pid); one
// that answered: the READY with its commit, else with its title (shares.ts); a tools item has no commit and the tools
// runner builds one at a time: its newest READY; none for a tools item built by hand. And what a build like it usually
// costs on its own (expected.ts). Pure, no $.
import type { BoardData, Flight } from '../model.ts'
import type { Built } from './buildcosts.ts'
import { expected, toolsBuildOf } from './expected.ts'
import type { ShareLane } from './sessionlane.ts'
import type { Answered } from './shares.ts'
import { plain } from './text.ts'

const same = (a: string, b: string) => plain(a).trim().toLowerCase() === plain(b).trim().toLowerCase()

// What the build of <f> that answered READY cost: its commit's, else its title's, else for the tools the newest; null
// when none answered
function answeredCost(answered: Answered[], lane: ShareLane, f: Flight) {
  const mine = answered.filter((a) => a.lane === lane).map((a) => ({ ...a, words: a.result.split(' ') })).reverse()
  const found = (f.commit ? mine.find((a) => (a.words[1] ?? '').startsWith(f.commit!)) : undefined)
    ?? mine.find((a) => same(a.words.slice(2).join(' '), f.item)) ?? (lane === 'tools' ? mine[0] : undefined)
  return found?.units ?? null
}

export function ownCosts(d: BoardData, answered: Answered[], builds: Built[]) {
  const tools = d.tools?.flight
  const lanes: [Flight | null | undefined, ShareLane, number | null | undefined][] = [
    [d.flight, 'runner', d.building?.cost],
    [d.bugs?.flight, 'bugs', d.bugs?.building?.cost],
    [d.testfix?.flight, 'testfix', d.testfix?.building?.cost],
    [tools?.by === 'hand' ? null : tools, 'tools', toolsBuildOf(d)?.cost],
    [d.rust?.flight, 'rust', d.rust?.building?.cost],
  ]
  for (const [f, lane, running] of lanes) {
    if (!f) continue
    f.units = f.stages[0]?.state === 'running' ? running ?? null : answeredCost(answered, lane, f)
    f.usual = expected(builds, f.size || '', f.kind || '')
  }
}
