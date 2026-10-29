// Today's parked items sorted once (the maintainer, 2026-10-27: parked means blocked on a named condition, valuable items go
// to later, the rest is deleted). A fixed table: the watchdog's next look does each step whose item is still parked, then
// never again (state/.parked-sorted). To be removed once that marker is there.
export type Step = { lane: string; id: string; do: 'waits' | 'later' | 'remove' | 'unpark'; why: string }

const word = "the maintainer's word"
const wait = (lane: string, ids: string[], why: string): Step[] => ids.map((id) => ({ lane, id, do: 'waits', why }))

export const SORT: Step[] = [
  ...wait('app', ['ux-sweep'], word),
  ...wait('tools', ['the-usage-card-shows-who-used-what-in-on', 'board-window-layout'], word),
  ...wait('tests', ['test-layers-layers-test-the-code-keeps-t'], word),
  ...wait('bugs', ['error-d48383cbe6ba'], word),
  ...wait('tests', ['test-carets-carets-test-a-line-s-title-o', 'test-components-components-test-an-opene',
    'test-pages-pages-test-settings-has-a-git', 'unittest-loader-failedtest-test-jiracomm'], 'maintenance mode'),
  { lane: 'tools', id: 'a-build-that-changes-a-screen-runs-ux-ch', do: 'later',
    why: 'a States and Words check before a screen ships: three confusing rows shipped on 2026-10-22; cut for its cost, 5 to 10 % more per screen build' },
  { lane: 'tools', id: 'public-copy-on-the-maintainer-s-public-github', do: 'later',
    why: 'PR Watch for others, from a filtered export with a Buy Me a Coffee link; not now (the maintainer)' },
  { lane: 'tools', id: 'a-build-that-changes-the-page-takes-the', do: 'remove', why: 'cut in the groom of 2026-10-23: pictures per build undo batched releases' },
  { lane: 'tools', id: 'an-in-flight-card-shows-each-check-and-f', do: 'remove', why: 'cut in the groom of 2026-10-23: a board label; the board becomes an egui window' },
  { lane: 'tools', id: 'the-personal-copy-s-release-copy-goes-pa', do: 'remove', why: 'cut in the groom of 2026-10-23: a personal mirror, never blocks a release' },
  { lane: 'bugs', id: 'error-274887f2a40b', do: 'remove', why: "duplicate of the rogue check's fix, ticket or chat window item" },
  { lane: 'bugs', id: 'error-c4da1a6af7b3', do: 'remove', why: 'the same as libfile-find' },
  { lane: 'app', id: 'pr-watch-in-rust-someday', do: 'remove', why: 'replaced by the Rust lane (DECISIONS 2026-10-29, PR Watch moves to Rust one piece at a time)' },
  { lane: 'tools', id: 'board-window', do: 'unpark', why: 'waits only for an item: back with its needs (board-window-layout)' },
]

type Seen = { lane: string; id: string; waits: string[] }

// The steps whose item is parked in the step's lane; a waits step only while the item has no waits yet
export function stepsDue(steps: Step[], parked: Seen[]): Step[] {
  return steps.filter((s) => {
    const p = parked.find((x) => x.lane === s.lane && x.id === s.id)
    return p !== undefined && (s.do !== 'waits' || p.waits.length === 0)
  })
}

const KINDS: [Step['do'], (n: number) => string][] = [
  ['waits', (n) => `${n} got a Waits line`],
  ['later', (n) => `${n} to later`],
  ['remove', (n) => `${n} deleted`],
  ['unpark', (n) => `${n} back in its queue`],
]

// The one line for the steps that moved: '' for none
export function sortLine(went: Step[]): string {
  const parts = KINDS.map(([k, say]) => [went.filter((s) => s.do === k).length, say] as const).filter(([n]) => n > 0).map(([n, say]) => say(n))
  return parts.length > 0 ? `Parked items sorted once: ${parts.join(', ')}` : ''
}
