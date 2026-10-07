// The whole board for one story: the story, planning, a row per subtask and repo, the bar,
// the legend, acceptance, the branches, next and waits, the PRs that need you, channels, sessions, stories, Slack; and
// the Jira card alone, for the board's own Jira timer.
import type { BoardData, Data, Jira, Tone } from '../model.ts'
import { acceptance, acceptanceFromTable, planning } from './acceptance.ts'
import { channelsIn, joinedChannels, registries, type Ref } from './chans.ts'
import { severity } from './ci.ts'
import type { Facts } from './facts.ts'
import { jiraCard, xmlUpdated } from './jira.ts'
import { foundIn, locate, siblingRepo } from './locate.ts'
import { listSessions, slackLinks, storyList } from './sessions.ts'
import { stack } from './stack.ts'
import { subtask, type Job, type ReadSubtask } from './subtask.ts'
import { basename, join, keysIn, plain, pool, repoAlias, repoPart, short, STEPS, whereRepos, escapeRe } from './words.ts'

// What the board asks for: the session's folder, a picked key (or ''), the tickets folder, pr-watch's state folder, the
// channels this session joined, Jira's "seen" (null: Jira is read apart), and the clock as HH:MM (now when left out)
export type Ask = { cwd: string; key: string; tickets: string; state: string; joined: Ref[]; jiraSeen: Record<string, string> | null; now?: string }

const two = (n: number) => String(n).padStart(2, '0')
// What to do next while planning: the first of the ticket-workflow skill's steps 1–6 not done
const NEXT_STEP: Record<string, string> = { Read: 'Read the ticket with the jira-ticket skill', Brief: 'Brief the ticket',
  Architecture: 'Check the architecture', Survey: 'Survey the repo', Order: 'Order the subtasks', 'WORK.md': 'Write WORK.md' }

export async function build(facts: Facts, ask: Ask): Promise<Data> {
  const at = await locate(facts, ask.cwd, ask.key, ask.tickets)
  if (!at.ok) {
    if (!at.root) return { ok: false, why: at.why }
    // No story to draw: the repo's stories still, to pick one from
    const [sessions, me] = await listSessions(facts, ask.state, new Set([at.service!]))
    const [stories, loose] = await storyList(facts, at.tickets!, at.service!, at.head!, '', await facts.local(at.root), sessions)
    const repo = repoPart(at.service!, (await facts.siblings(at.root)).map(basename))
    return { ok: false, why: at.why, service: at.service, repo, stories, no_story: loose, me }    // me: the board keeps the pick under it
  }
  const { root, service, head, folder, work, workText, storyKey, sx, rows, subsKeys } = at
  const chans = await channelsIn(facts, folder)
  const people: Record<string, string> = Object.assign({}, ...chans.map((c) => c.people))
  const byKey = new Map(rows.map((r) => [r['subtask'], r]))
  const currentKey = keysIn(head)[0] || ''
  const inProgress = new Set(Object.keys(work?.progress || {}))
  const mine = service.split('-').at(-1)!

  // Every repo beside this one with a branch carrying a subtask's key is read for it, named in Where or not (the
  // maintainer, 2026-10-07: API-3853's open PRs in architecture and platform hid behind a 100% bar)
  const elsewhere = await foundIn(facts, root, subsKeys)
  const jobs: Job[] = []
  for (const k of subsKeys) {
    const r = byKey.get(k) || {}
    const title = plain((r['title'] || at.xmls.get(k)?.summary || '').replace(/^\[[^\]]+\]\s*/, ''))
    // One row per repo the Where cell names, home first; a later name that is no repo is a word of the note
    const parts: [name: string, repo: string | null, other: string][] = []
    const names = whereRepos(r['where'] || '')
    for (const [i, name] of (names.length ? names : ['']).entries()) {
      let other = name.toLowerCase()
      if (['', mine, service].includes(other)) other = ''
      let repo: string | null = root
      if (other) {
        repo = people[other] || await siblingRepo(facts, root, other)
        if (repo && !(await facts.exists(repo))) repo = null
        if (i && !repo) continue
      }
      if (parts.every((q) => q[1] !== repo)) parts.push([other || mine, repo, other])
    }
    for (const repo of elsewhere.get(k) || []) {
      const alias = repoAlias(service, basename(repo))
      if (parts.every((q) => q[1] !== repo)) parts.push([alias, repo, alias])
    }
    const blocks = work?.todoBlocks[k] || []
    const partNames = parts.map((q) => q[0])
    const here = Math.max(0, parts.findIndex((q) => q[1] === root))     // the row the checked-out branch is on
    const says = (heading: string, n: string) => new RegExp('(?<![\\w-])' + escapeRe(n) + '(?![\\w-])', 'i').test(heading)
    parts.forEach(([name, repo, other], i) => {
      const several = parts.length > 1
      // the row's own Todo block names its repo ("### KEY (platform), …"); the home row also takes one that names no
      // repo of this subtask
      const todo = !several ? null : blocks.find((b) => says(b.heading, name)) ||
        (i === 0 ? blocks.find((b) => !partNames.some((n) => says(b.heading, n))) || {} : {})
      const current = k === currentKey && i === here
      jobs.push({ key: k, title, where: other, repo, current, active: current || inProgress.has(k), todo,
        part: several ? { id: i === 0 ? k : k + '@' + name, name, home: i === 0 } : null })
    })
  }
  const subs = await pool(jobs, 3, (j) => subtask(facts, j, work, folder, head))
  const plan = await planning(facts, folder, storyKey, workText, work, subs.some((s) => s.steps[0]!.state === 'done'))
  const total = subs.length * STEPS.length
  const done = subs.reduce((n, s) => n + s.done, 0)
  const legend = ([['needs you', 'red'], ['running', 'blue'], ['waiting', 'amber'], ['blocked', 'amber'], ['approved', 'green'], ['merged', 'green'],
    ['to do', 'dim']] as [string, Tone][]).flatMap(([label, tone]) => {
    const count = subs.filter((s) => s.group === label).length
    return count ? [{ label, count, tone }] : []
  })
  const segments = (['green', 'blue', 'red', 'amber'] as Tone[]).flatMap((tone) => {
    const steps = subs.filter((s) => s.tone === tone).reduce((n, s) => n + s.done, 0)
    return steps ? [{ tone, steps }] : []
  })
  const cur = subs.find((s) => s.current) || subs.find((s) => s.active)
  let next = ''
  if (!plan.done) next = NEXT_STEP[plan.steps.find((s) => s.state !== 'done')!.name] || ''
  else if (cur) {
    next = cur.next && cur.next + (cur.next.includes(cur.key) ? '' : ' (' + cur.key + ')')
    if (!cur.next) {
      const later = subs.find((s) => s.group !== 'merged' && s !== cur)
      next = later && later.next ? later.key + ': ' + later.next : ''
    }
  }
  // Every open PR of the story that needs you (required CI failed, changes asked, comments), and the approved ones
  const open = subs.flatMap((s) => s.prs.filter((p) => p.state === 'OPEN').map((p) => ({ ...p, key: s.key })))
  const pick = (p: (typeof open)[number]) => ({ number: p.number, url: p.url, status: p.status, key: p.key })
  const joinedAll = await joinedChannels(facts, ask.joined, registries(ask.tickets, ask.state), root)
  const storyRepos = new Set([service, ...subs.flatMap((s) => (s.repo ? [basename(s.repo)] : []))])
  const [sessions, me] = await listSessions(facts, ask.state, storyRepos)
  const newest = chans.reduce<(typeof chans)[number] | null>((a, c) => {
    const t = (x: (typeof chans)[number]) => (x.last?.day || '') + (x.last?.time || '')
    return !a || t(c) > t(a) ? c : a
  }, null)
  const [stories, noStory] = await storyList(facts, at.tickets, service, head, storyKey, await facts.local(root), sessions)
  const now = new Date(await facts.nowMs())
  const data: BoardData = {
    ok: true, now: ask.now || `${two(now.getHours())}:${two(now.getMinutes())}`, service, branch: head, pinned: at.pinned,
    repo: repoPart(service, (await facts.siblings(root)).map(basename)),
    story: { key: storyKey, code: work?.code || /^([A-Z][A-Z0-9]*-\d+):/.exec(sx.summary || '')?.[1] || '',
      title: work?.title || plain((sx.summary || '').replace(/^[A-Z]+-\d+:\s*/, '')), kind: work?.kind || (sx.type || '').toLowerCase(), folder,
      work: work ? at.workPath : '' },
    planning: plan, subtasks: subs,
    bar: { done, now: subs.reduce((n, s) => n + s.now, 0), total, segments }, legend,
    acceptance: work?.acceptance.length ? await acceptanceFromTable(facts, work.acceptance, subs) : acceptance(subs, work?.acTotal || 0, work?.covers),
    stack: await stack(facts, subs), next, waits: subs.filter((s) => s.waits).map((s) => s.key + ' waits for ' + s.waits).join('; '),
    attention: open.filter((p) => p.tone === 'red').sort((a, b) => severity(a.status) - severity(b.status) || a.number - b.number).map(pick),
    approved: open.filter((p) => p.status === 'approved').map(pick),
    channels: chans.map((c) => ({ name: c.name, sides: c.sides, file: c.file, last: c.last?.time || '', unanswered: c.unanswered })),
    // Only channels still joined: one this session left, or that was closed, is counted, not listed
    joined: joinedAll.filter((c) => c.state === 'open'), joined_ended: joinedAll.filter((c) => c.state !== 'open').length,
    sessions, me, stories, no_story: noStory,
    jira: ask.jiraSeen === null ? null : await jiraCard(facts, storyKey, subsKeys, ask.jiraSeen, xmlUpdated(await facts.read(join(folder, storyKey + '.xml')))),
    slack: await slackLinks(facts, folder),
    buttons: { work: work ? at.workPath : '', channel: newest ? newest.file : '' },
    status: [storyKey, `${done}/${total}`, ...subs.filter((s) => s.group !== 'merged' && s.group !== 'to do')
      .map((s) => short(s.key) + (s.id !== s.key ? ' ' + s.part : '') + ' ' + s.brief)].join(' · '),
  }
  return data
}

// Only the Jira card, for the board's own 2-minute Jira read: a cold Jira (about 15 s) never holds up the board
export async function jiraOnly(facts: Facts, cwd: string, key: string, tickets: string, seen: Record<string, string>): Promise<Jira & { story?: string }> {
  const at = await locate(facts, cwd, key, tickets)
  if (!at.ok) return { ok: false, why: at.why, tickets: [], events: [], new: 0 }
  const card = await jiraCard(facts, at.storyKey, at.subsKeys, seen, xmlUpdated(await facts.read(join(at.folder, at.storyKey + '.xml'))))
  return { ...card, story: at.storyKey }
}

export type { ReadSubtask }
