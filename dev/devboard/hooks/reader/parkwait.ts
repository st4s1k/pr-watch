// What a parked item waits for (its `Waits:` lines) and when that is met. Parked means blocked on a named condition and
// goes back by itself (the maintainer, 2026-10-27: "by themselves, and tell me in one line what moved"). Pure: the
// watchdog (runner/ts/parkwaits.ts) and the board's Parked row share it.
//   state machine step <N>   met when done/ has an item `sm-step<N>` or `sm-step<N>-...` and none queued or parked has one
//   maintenance mode         met while state/MAINTENANCE is there
//   the maintainer's word    never met by itself
export type Wait =
  | { kind: 'step'; n: number }
  | { kind: 'maintenance' }
  | { kind: 'word' }
  | { kind: 'unknown'; text: string }

export function waitOf(text: string): Wait {
  const t = text.trim()
  const step = /^state machine step (\d+)$/i.exec(t)
  if (step) return { kind: 'step', n: Number(step[1]) }
  if (/^maintenance mode$/i.test(t)) return { kind: 'maintenance' }
  if (/^the maintainer['’]?s word$/i.test(t)) return { kind: 'word' }
  return { kind: 'unknown', text: t }
}

export type Facts = { maintenance: boolean; done: string[]; open: string[] }   // ids; open = queued + parked

const ofStep = (n: number) => (id: string) => id === `sm-step${n}` || id.startsWith(`sm-step${n}-`)

export function stepDone(n: number, facts: Facts): boolean {
  const mine = ofStep(n)
  return facts.done.some(mine) && !facts.open.some(mine)
}

export function met(wait: Wait, facts: Facts): boolean {
  if (wait.kind === 'step') return stepDone(wait.n, facts)
  return wait.kind === 'maintenance' && facts.maintenance
}

export type Parked = { lane: string; id: string; title: string; waits: string[] }
export type Back = { lane: string; id: string; title: string; why: string }

// Which parked items go back (all their waits met) and which have a wait nobody can read. No waits: neither.
export function due(parked: Parked[], facts: Facts): { back: Back[]; cant: { lane: string; id: string; text: string }[] } {
  const back: Back[] = []
  const cant: { lane: string; id: string; text: string }[] = []
  for (const p of parked) {
    const waits = p.waits.map(waitOf)
    const bad = waits.find((w) => w.kind === 'unknown')
    if (bad?.kind === 'unknown') cant.push({ lane: p.lane, id: p.id, text: bad.text })
    else if (waits.length > 0 && waits.every((w) => met(w, facts))) {
      back.push({ lane: p.lane, id: p.id, title: p.title, why: p.waits.join(' and ') })
    }
  }
  return { back, cant }
}

// The words a Parked row shows for its waits: '' none
export function waitLabel(waits: string[]): string {
  const bad = waits.map(waitOf).find((w) => w.kind === 'unknown')
  if (bad?.kind === 'unknown') return `can't check '${bad.text}'`
  return waits.length > 0 ? `waits: ${waits.join('; ')}` : ''
}

// One line a condition: "Moved to queue: 2 items (maintenance mode)"
export function movedLines(back: { why: string }[]): string[] {
  const count = new Map<string, number>()
  for (const b of back) count.set(b.why, (count.get(b.why) ?? 0) + 1)
  return [...count].map(([why, n]) => `Moved to queue: ${n} item${n === 1 ? '' : 's'} (${why})`)
}
