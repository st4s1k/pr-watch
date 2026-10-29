// run-queue.sh queue-unarchive: the old dev/queue/archive/<lane>/ sorted once, then gone (the maintainer, 2026-10-24:
// "move all items that we cut to parked queue when it's there, I wanna see what we cut"; "Parked for cut, git for rest").
// Each file's last line "Dropped: <time> · <why>" tells which it is: a why that says merged, folded or queued in the same
// commit (queuedir.ts isReplaced) is a replaced version, deleted; every other is cut, parked in parked/<lane>/ with
// "Parked: <that time> · cut: <why>". Titles are not matched: a remove+add often rewords them. It prints the totals, the
// counts per lane and each parked title. No archive folder: "already sorted", nothing done. One-off: the tools runner
// runs it at its start until the folder is gone, then a tools item deletes it with its test.
import { existsSync, readdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import * as queuedir from '../queuedir.mjs'
import { cutWhy, isReplaced, titleOf } from '../queuedir.ts'

export const USAGE = {
  args: '',
  help: `the old dev/queue/archive/<lane>/ sorted once, then gone (the maintainer, 2026-10-24: "Parked for cut, git for rest"): cut items parked, replaced ones deleted.\n` +
    'One-off: the tools runner runs it at its start until the folder is gone.',
}

const DROPPED = /\n*Dropped: (\d{4})-(\d\d)-(\d\d) (\d\d):(\d\d) · ([^\n]*)\s*$/   // the line the archive added

// [{ name, text, at, why }] of the lane's archived files: the text without its Dropped line
function archived(where) {
  return queuedir.itemsIn(where).map(({ name, text }) => {
    const m = DROPPED.exec(text)
    const at = m ? new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]), Number(m[4]), Number(m[5])) : new Date()
    return { name, text: m ? text.replace(DROPPED, '') : text, at, why: m ? m[6].trim() : 'archived with no why' }
  })
}

export function main() {
  const root = join(queuedir.ROOT, 'archive')
  if (!existsSync(root)) {
    console.log('already sorted: no archive folder')
    return 0
  }
  const lines = []
  const parked = []
  let cuts = 0
  let gone = 0
  queuedir.locked(() => {
    for (const lane of readdirSync(root).sort()) {
      let cut = 0
      let replaced = 0
      for (const { name, text, at, why } of archived(join(root, lane))) {
        if (isReplaced(why)) {
          replaced++
          continue
        }
        queuedir.keepParked(lane, name, text, cutWhy(why), at)
        parked.push(`parked: ${titleOf(text) || name}`)
        cut++
      }
      cuts += cut
      gone += replaced
      const line = `${lane}: ${cut} cut, ${replaced} replaced or merged`
      queuedir.say(line)
      lines.push(line)
    }
    rmSync(root, { recursive: true, force: true })
    queuedir.saveCuts(`queue: the archive sorted: ${cuts} cut parked, ${gone} replaced or merged removed`)
  })
  console.log([`the archive sorted: ${cuts} cut parked, ${gone} replaced or merged removed`, ...lines, ...parked].join('\n'))
  return 0
}
