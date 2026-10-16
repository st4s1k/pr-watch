// The boards' and the tools' own releases (the maintainer, 2026-10-13: "any changes pushed to the repo should be
// included into the release card and have a notification, I wanna see a notification when I improve ticketboard or
// devboard"): main's own commits (origin/main, --first-parent) that touch dev/ or plugins/, newest first. One that
// changes a board's plugin.json is that board at the version it has there ("Dev board 1.27.3", "Ticket board 0.37.4"),
// the rest "Tools"; queue, memory and notes commits and merges are none, and so is a push of only design documents
// (dev/specs/; the maintainer, 2026-10-15, "ok": a spec is not yet shipped). A board's version is read once per commit
// and kept in state/.progress-boards.json (a commit never changes). PR Watch's own releases leave these out
// (releases.ts): the app never ships dev/ or plugins/.
import type { Release } from '../model.ts'
import { iso, when } from './clock.ts'
import { asRecord, out, readJson, replace, type Io } from './io.ts'
import { filesOf } from './paths.ts'

const BOARDS = [{ kind: 'devboard', name: 'Dev board', file: 'dev/devboard/.claude-plugin/plugin.json' },
  { kind: 'ticketboard', name: 'Ticket board', file: 'plugins/ticketboard/ticketboard/.claude-plugin/plugin.json' }] as const
const SKIP = /^(dev\/(work|memory|notes)|work\.md:|WORK\.md:|Merge |Release )/
const NAMED = /^(dev ?board|ticket ?board)( mod)? \d+\.\d+\.\d+: /i      // "Ticketboard 0.37.4: …": the line names it already
const SPECS_ONLY = (files: string[]) => files.length > 0 && files.every((x) => x.startsWith('dev/specs/'))
const READ = 40                                                          // the commits looked at, newest first

const versionOf = (json: string) => {
  try {
    return String(JSON.parse(json).version || '')
  } catch {
    return ''
  }
}

export async function boardReleases(io: Io): Promise<Release[]> {
  const f = filesOf(io)
  const log = await out(io, 'git', '-C', f.repo, 'log', '--first-parent', '--format=%x00%H%x09%cI%x09%s', '--name-only', '-n',
    String(READ), 'origin/main', '--', 'dev', 'plugins')
  const file = f.at('.progress-boards.json')
  const kept = asRecord(await readJson(io, file)) as Record<string, string>
  let changed = false
  const got: Release[] = []
  for (const block of log.split('\x00').slice(1)) {
    const [head = '', ...files] = block.split('\n')
    const [sha = '', time = '', subject = ''] = head.split('\t')
    const names = files.filter(Boolean)
    if (!sha || SKIP.test(subject) || SPECS_ONLY(names)) continue
    const board = BOARDS.find((b) => files.includes(b.file))
    let tag = 'Tools'
    if (board) {
      const key = sha + ':' + board.kind
      if (!(key in kept)) {
        kept[key] = versionOf(await out(io, 'git', '-C', f.repo, 'show', sha + ':' + board.file))
        changed = true
      }
      tag = board.name + (kept[key] ? ' ' + kept[key] : '')
    }
    const at = iso(time)
    got.push({ tag, kind: board ? board.kind : 'tools', sha, titles: [subject.replace(NAMED, '')], when: at ? when(at, io.now) : '',
      ...(at ? { at: at.getTime(), minutes: Math.round((io.now.getTime() - at.getTime()) / 60000) } : {}) })
  }
  if (changed) await replace(io, file, JSON.stringify(kept))
  return got
}
