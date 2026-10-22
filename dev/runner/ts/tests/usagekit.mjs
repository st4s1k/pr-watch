// The usage tests' shared parts (usagegate, usageauto, usagetenths, usagesession): a temp folder that is the tools root
// (usage/, state/, sessions/) and the home (.claude/projects/), usage.ts run in it with a fixed clock and a made-up
// Anthropic (none unless a test gives one): never the live state/ nor the network. Moments are microseconds (py.ts).
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { live, main } from '../../../usage/usage.ts'
import { usageWorld } from '../../../usage/usageworld.mjs'
import { DAY, HOUR, isoformat, MINUTE, strftime } from '../../../usage/py.ts'
import { tempDir } from './tempdir.mjs'

export { DAY, HOUR, MINUTE }
export const iso = (at) => isoformat(Math.round(at))                 // a span times a fraction: to the microsecond, as timedelta
export const hm = (at) => strftime(at, '%a %H:%M')                  // a time the gate says with its day
export const room = (at, now) => strftime(at, strftime(at, '%Y-%m-%d') === strftime(now, '%Y-%m-%d') ? '%H:%M' : '%a %H:%M')
export const local = (y, mo, d, h = 0, mi = 0) => new Date(y, mo - 1, d, h, mi).getTime() * 1000   // this Mac's time

export function write(path, data) {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, typeof data === 'string' ? data : JSON.stringify(data))
}

export const read = (path) => JSON.parse(readFileSync(path, 'utf8'))

// A test's own tools root and home; `now` the test's clock: a Wednesday in mid-July, this Mac's time, two weeks from
// any change of the clocks either way, north or south (a week that crossed one moved the rate's day by an hour: the
// Python tests failed so on 2026-10-23, before the clocks went back on the 25th)
export const NOW = local(2026, 7, 15, 14, 0) + 123000
export function usageCase(it) {
  const d = tempDir(it, 'usage')
  const now = NOW
  const c = {
    d,
    now,
    state: join(d, 'state'),
    at: (part, name) => join(d, part, name),
    world: (more = {}) => usageWorld({ tools: d, home: d, now: () => c.now, fetchUsage: async () => null, out: () => {}, err: () => {}, ...more }),

    // What /usage says now, kept fresh beside usage.ts: live() takes it without asking Anthropic. Stamped an hour ahead:
    // live() drops a reading over 5 min old, so a test stalled that long would find none
    reading(week, reset, more = {}) {
      write(c.at('usage', 'usage-live.json'), { at: iso(c.now + HOUR), window: 10.0, window_reset: iso(c.now + 2 * HOUR),
        week, week_reset: iso(reset), ...more })
    },
    rule: (rule) => write(c.at('state', 'gate.json'), rule),

    // usage.ts with these arguments: its exit status, what it printed and what it said on stderr
    async run(...args) {
      const [out, err] = [[], []]
      const code = await main(args, c.world({ out: (line) => out.push(line + '\n'), err: (text) => err.push(text) }))
      return { code, out: out.join(''), err: err.join('') }
    },
    async gate(...figures) {
      const r = await c.run('--gate', ...figures)
      return [r.code, r.err]
    },

    // live() now with Anthropic made up to say `week` % and `weekReset` (the kept reading removed first: live() would
    // take it): the reading it keeps, as usage-live.json holds it
    async fetched(week, weekReset) {
      rmSync(c.at('usage', 'usage-live.json'), { force: true })
      const fetchUsage = async () => ({ five_hour: { utilization: 1.0, resets_at: iso(c.now) }, seven_day: { utilization: week, resets_at: iso(weekReset) } })
      await live(c.world({ fetchUsage }), c.now)
      return read(c.at('usage', 'usage-live.json'))
    },

    // A session log under the temp home: [when, units] each, as output tokens (5 units each); the cache dropped
    replies: (...spent) => c.log('x', 's', ...spent),

    // The log `name` (a session's id, or its subagent's path under it) in the project folder `project`
    log(project, name, ...spent) {
      const lines = spent.map(([at, units], i) => JSON.stringify({ timestamp: iso(at), requestId: `r${i}`,
        message: { id: `m${i}`, model: 'claude-opus', usage: { output_tokens: units / 5 } } }))
      write(join(d, '.claude', 'projects', project, name + '.jsonl'), lines.join('\n') + '\n')
      rmSync(c.at('usage', 'usage-cache.json'), { force: true })
    },

    // A runner session's answer file, its id beside it (sessions/<time>-<label>.txt.sid), named at `at`
    runner: (sid, at, label = 'build') => write(join(d, 'sessions', `${strftime(at, '%Y%m%d-%H%M%S')}-${label}.txt.sid`), sid + '\n'),
    exists: (path) => existsSync(path),
  }
  mkdirSync(c.state, { recursive: true })
  return c
}
