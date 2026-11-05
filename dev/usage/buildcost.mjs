// run-queue.sh buildcost [since]: each runner build session's own time and cost, for comparing builds (the workflows
// trial, 2026-10-07: the maintainer, "keep an eye on those workflows, tell me how they perform"). The same figure
// queue.log prints per session (run-queue.sh usage --session). A build's own cost is its transcript (Claude Code's folder
// of the clone's sessions, ~/.claude/projects/<the clone's path>/<sid>.jsonl, the sid in sessions/<answer>.sid) plus
// its subagents' and workflow agents' (<sid>/**/*.jsonl), in the usage units (Rust's, logs.ts keeps the reply reading); its time from its first reply to its last.
//
//     run-queue.sh buildcost 20261007-0148    the build sessions whose answer file starts at or after that stamp
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { cut } from '../runner/ts/queuefile.ts'
import { fixed, left, parse, right, round, seconds } from './py.ts'
import { replies } from './logs.ts'
import { logsUnder } from './usageworld.mjs'

// The last id in an answer's .sid file (a session that went on in another has its new id last)
const lastSid = (file) => readFileSync(file, 'utf8').split('\n').map((l) => l.trim()).filter(Boolean).at(-1)
const repliesOf = (path) => replies(readFileSync(path, 'utf8'))
const agentsOf = (project, sid) => (existsSync(join(project, sid)) ? logsUnder(join(project, sid)) : [])

// One line per build session named from `since` on, in its answer file's order: its stamp, model, how, minutes, main
// and subagents' M units, its agents' log count and its result
export function buildCosts(tools, project, since = '20261006') {
  const sessions = join(tools, 'sessions')
  const lines = []
  for (const name of readdirSync(sessions).filter((n) => n.endsWith('-build.txt.sid') && !n.startsWith('.')).sort()) {
    const base = join(sessions, name.slice(0, -4))
    if (cut(basename(base), 8) < cut(since, 8) || basename(base) < since) continue
    const sid = lastSid(join(sessions, name))
    const main = join(project, sid + '.jsonl')
    if (!existsSync(main)) continue
    let r = repliesOf(main)
    let subs = agentsOf(project, sid)
    let sr = subs.flatMap(repliesOf)
    const how = existsSync(base + '.how') ? readFileSync(base + '.how', 'utf8').split(/\r\n|\r|\n/) : ['?', '?']
    if (how.at(-1) === '' && how.length > 1) how.pop()
    // a build after plan sessions or failed builds counts them too: its .how names them (4th line the plan sessions'
    // answer files, 5th the failed builds'; runner/ts/session.ts)
    for (const other of how.slice(3, 5).join(' ').split(/\s+/).filter(Boolean)) {
      const file = join(sessions, basename(other) + '.sid')
      if (!existsSync(file)) continue
      const osid = lastSid(file)
      const om = join(project, osid + '.jsonl')
      const osubs = agentsOf(project, osid)
      if (existsSync(om)) r = [...r, ...repliesOf(om)]
      subs = [...subs, ...osubs]
      sr = [...sr, ...osubs.flatMap(repliesOf)]
    }
    const times = [...r, ...sr].map(([t]) => t).sort((a, b) => Number(a > b) - Number(a < b))
    const [t0, t1] = [parse(times[0]), parse(times.at(-1))]
    let ans
    try {
      ans = readFileSync(base, 'utf8').trim().split(/\r\n|\r|\n/).at(-1) || '(no answer)'
    } catch {
      ans = '(running)'
    }
    const title = ans.startsWith('READY') ? cut(ans.split(' ').slice(2).join(' '), 60) : cut(ans, 60)
    const units = (rows) => rows.reduce((n, [, u]) => n + u, 0)
    lines.push(`${cut(basename(base), 15)} ${left(how.length > 1 ? how[1] : '?', 6)} ${left(how[0], 36)} ` +
      `${right(String(round(seconds(t1 - t0) / 60)), 3)} min  main ${right(fixed(round(units(r) / 1e6, 2), 2), 5)} M  ` +
      `sub ${right(fixed(round(units(sr) / 1e6, 2), 2), 5)} M (${subs.length} files)  ${title}`)
  }
  return lines
}
