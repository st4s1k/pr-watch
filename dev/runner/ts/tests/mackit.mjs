// The ticket sessions that wait for the Mac (runner/ts/macwait.ts) for the fake worlds, from <looks>: one each time it is
// asked, each a list ({ failed }: the read failed); the last stays; none given: nobody waits.
export const asked = (looks) => (looks.length > 1 ? looks.shift() : looks[0] ?? [])

// A session that waits, as `prw mac-waits --json` lists it (made-up key); since in seconds
export const WAITS = { pid: 4242, since: new Date(2026, 9, 21, 13, 17).getTime() / 1000, folder: '/w/ABC-101', key: 'ABC-101' }
