// run-queue.sh tools-work: the tools' own queue (work.md) as the tools runner (runner/ts/toolsland.ts) changes it; the
// text itself: runner/ts/toolswork.ts.
//
//   tools-work first <work.md|->                        the first item of its "## Queue (in order)": its bold title (one
//                                                       that runs onto its next line read whole); nothing: empty
//   tools-work text <work.md|->                         that item's whole text, title and body, its words on one line:
//                                                       what the runner counts its builds by; nothing: empty
//   tools-work unread <work.md|->                       the first line of its Queue that starts no item it can read and
//                                                       belongs to none (not "1. **<title>** ..."); nothing: none
//   tools-work done <work.md> <title> <sha> <summary> [<item file>]
//                                                       the item out of the Queue, at the end of "## Done" with its
//                                                       commit and a paragraph of what it did; the title and tag from
//                                                       <item file> (dev/queue/tools/) when no Queue item has the title
//   tools-work park <work.md> <title> <why> <branch> [<item file>]
//                                                       the item out of the Queue, under "## Waiting for the
//                                                       maintainer" (made after the Queue when missing) with why, the
//                                                       branch kept for a look ("none": nothing was committed) and its
//                                                       own text, to put it back by hand once settled; the text from
//                                                       <item file> (dev/queue/tools/) when no Queue item has the title
//   tools-work unqueue <work.md>                        the "## Queue (in order)" and its items taken out: the queue is
//                                                       the folder dev/queue/tools/ (runner/ts/queuedir.mjs)
//
// done and park exit 1 when no Queue item has that title; done still writes its Done entry and exits 0 when work.md has
// no Queue at all; park writes nothing unless it has the item's file.
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { done, first, hasQueue, park, unqueue, unread, whole } from '../toolswork.ts'

const USAGE = `usage: run-queue.sh tools-work first|text|unread <work.md|->
       run-queue.sh tools-work done <work.md> <title> <sha> <summary> [<item file>]
       run-queue.sh tools-work park <work.md> <title> <why> <branch> [<item file>]
       run-queue.sh tools-work unqueue <work.md>`

const SAYS = { first, text: whole, unread }

export function main(args) {
  const [how = '', path = ''] = args
  if (how === 'unqueue' && args.length === 2) {
    const text = readFileSync(path, 'utf8')
    if (unqueue(text) !== text) writeFileSync(path, unqueue(text))
    return 0
  }
  if (Object.hasOwn(SAYS, how) && args.length === 2) {
    console.log(SAYS[how](readFileSync(path === '-' ? 0 : path, 'utf8')))
    return 0
  }
  if (!['done', 'park'].includes(how) || ![5, 6].includes(args.length)) {
    console.error(USAGE)
    return 1
  }
  const [, , name, a, b, itemFile = ''] = args
  const text = readFileSync(path, 'utf8')
  const fileText = itemFile && existsSync(itemFile) ? readFileSync(itemFile, 'utf8') : null
  const changed = how === 'done' ? done(text, name, a, b, fileText) : park(text, name, a, b, fileText, new Date())
  if (changed.text !== text) writeFileSync(path, changed.text)
  if (!changed.found && !(how === 'done' && !hasQueue(text))) {   // no Queue: the folder has the item
    console.error(`tools-work ${how}: no Queue item is titled '${name}'`)
    return 1
  }
  return 0
}
