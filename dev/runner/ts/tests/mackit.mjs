// The ticket sessions that wait for the Mac (runner/ts/macwait.ts) for the fake worlds, from <looks>: one each time it is
// asked, each a list (null: PR Watch has no such word); the last stays; none given: nobody waits.
export const asked = (looks) => (looks.length > 1 ? looks.shift() : looks[0] ?? [])

// A session that waits, as `pr-watch-ctl.sh mac-waits --json` lists it (made-up key)
export const WAITS = { pid: 4242, since: '2026-10-21T13:17:00', folder: '/w/ABC-101', key: 'ABC-101' }
