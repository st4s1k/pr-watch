// run-queue.sh limit-alert: one macOS notification when the week's Claude limit really blocks (the maintainer,
// 2026-10-07: "notify me when usage runs out"). Every 5 min it reads the live usage (usageworld.mjs's address, Claude Code's
// own login) and the runners' log; it notifies once and ends when the week is locked (seven_day.locked_reason set) or a
// runner session logs a usage limit. The week showing 100 % alone does not count: it kept working at 100 %.
import { spawnSync } from 'node:child_process'
import { appendFileSync, closeSync, fstatSync, openSync, readSync, statSync } from 'node:fs'
import { ymdhm } from '../devboard/hooks/reader/clock.ts'
import { fetchRaw } from './usageworld.mjs'

const LIMITED = /usage limit|hit your .*limit|limit reached/i
const EVERY = 300                                    // seconds between two looks

// queue.log from byte `start` on, as text, and its size now (a log that is shorter than `start` was moved at midnight:
// today's file starts over, so it is read from its first byte)
function readFrom(log, start) {
  let fd
  try {
    fd = openSync(log, 'r')
  } catch {
    return { added: '', size: start }               // between the midnight move and the new file: look again later
  }
  try {
    const size = fstatSync(fd).size
    const from = start > size ? 0 : start
    const buf = Buffer.alloc(size - from)
    readSync(fd, buf, 0, buf.length, from)
    return { added: buf.toString('utf8'), size }
  } finally {
    closeSync(fd)
  }
}

// The notification, and its line in queue.log
function notify(log, text) {
  spawnSync('osascript', ['-e', `display notification "${text}" with title "Claude usage" sound name "Glass"`])
  appendFileSync(log, `${ymdhm(new Date())} usage alert: ${text}\n`)
}

// Looks every 5 min until the limit blocks, then says so once: `log` the runners' queue.log
export async function limitAlert(log, { fetchUsage = fetchRaw, sleep = (s) => new Promise((r) => setTimeout(r, s * 1000)),
  tell = (text) => notify(log, text) } = {}) {
  let start = statSync(log).size
  for (;;) {
    let why = ''
    try {
      const week = ((await fetchUsage()) || {}).seven_day || {}
      if (week.locked_reason) why = `the week's limit is reached (${week.locked_reason}); press Full reset to go on`
    } catch {}
    const { added, size } = readFrom(log, start)
    start = size
    if (!why && LIMITED.test(added)) why = 'a runner session hit the usage limit; press Full reset to go on'
    if (why) {
      tell(why)
      return 0
    }
    await sleep(EVERY)
  }
}
