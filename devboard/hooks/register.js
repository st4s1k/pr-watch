// devboard: /devboard opens a pane with everything the pr-watch development flow runs (runner, watchdog, build, test,
// sessions, queue, releases, usage, log), read again every 5 s while it is open; one line under the prompt, read
// every 30 s while it is closed. Every number comes from `progress.py --peek --json`: this file only draws it.
// Only in an interactive session opened in ~/Workspace/pr-watch or ~/Workspace/pr-watch-tools; anywhere else
// (service repos, pr-watch's worktrees, the runner's claude -p builds, PR Watch's review sessions) it does nothing.
// Module variables reset on every reload (each save under --plugin-dir); session.start sets them again.
import { blocks, endQuestion, statusLine } from './words.js'

const PANE = 'devboard'
const PLACES = ['/Workspace/pr-watch', '/Workspace/pr-watch-tools']
const OPEN_EVERY_MS = 5000
const CLOSED_EVERY_MS = 30000
const KEEP = 'Keep it running'
const END = 'End it'

let tools = ''          // ~/Workspace/pr-watch-tools, set once the session is one of PLACES
let isOpen = false
let data = null         // progress.py's last answer
let problem = ''        // why the last read failed, if it did
let inflight = null     // the read that runs now: one at a time

// Top-level, so validate can follow $ into them
async function read($) {
  try {
    const r = await $.process.run(['/usr/bin/python3', tools + '/progress.py', '--peek', '--json'],
      { cwd: tools, timeoutMs: 60000 })
    if (r.exitCode !== 0) throw new Error('exit ' + r.exitCode + ': ' + (r.stderr.trim().split('\n').pop() || ''))
    data = JSON.parse(r.stdout)
    problem = ''
  } catch (err) {
    problem = 'could not read progress.py: ' + err.message
  }
  $.ui.status(problem || statusLine(data))
  $.ui.invalidate('ui.render')
}

function refresh($) {
  if (!inflight) inflight = read($).finally(() => { inflight = null })
  return inflight
}

// End asks first, then reads again: only a pid that is still one of the runner's sessions is ended
async function endSession($, s) {
  let answer
  try {
    answer = await $.ui.ask(endQuestion(s), { options: [KEEP, END], header: 'End session' })
  } catch (err) {
    return                                     // dismissed
  }
  if (answer !== END) return
  await refresh($)
  const still = data && data.sessions && data.sessions.runner.some((r) => r.pid === s.pid && r.label === s.label)
  if (!still) {
    $.ui.toast('The ' + s.label + ' session (pid ' + s.pid + ') had already ended.')
    return
  }
  try {
    const r = await $.process.run(['/bin/kill', s.pid], { timeoutMs: 10000 })
    $.ui.toast(r.exitCode === 0 ? 'Ended the ' + s.label + ' session (pid ' + s.pid + ').'
      : 'Could not end it: ' + r.stderr.trim())
  } catch (err) {
    $.ui.toast('Could not end it: ' + err.message)
  }
  await refresh($)
}

export function register(on) {
  on('session.start', async ($, e, next) => {
    const home = await $.env.get('HOME')
    const cwd = (e.cwd || '').replace(/\/+$/, '')
    if (!e.isInteractive || !home || !PLACES.some((p) => cwd === home + p)) return next(e)
    tools = home + '/Workspace/pr-watch-tools'
    // One pair of timers per loaded module; a reload stops them and the new module starts its own
    $.clock.every(OPEN_EVERY_MS, async () => {
      if (isOpen) await refresh($)
    })
    $.clock.every(CLOSED_EVERY_MS, async () => {
      if (!isOpen) await refresh($)
    })
    $.clock.after(1000, () => refresh($))       // the status line from the start, without holding the session up
    // Last: register throws on a taken name, and a throw skips the rest of this hook
    try {
      await $.command.register({ name: 'devboard', description: 'Open the dev board: runner, builds, tests, sessions, queue, usage', immediate: true })
    } catch (err) {
      $.ui.log('devboard: /devboard not added: ' + err.message)
    }
    return next(e)
  })

  on('command.run', { command: 'devboard' }, async ($) => {
    if (!tools) return { text: 'devboard runs only in ~/Workspace/pr-watch and ~/Workspace/pr-watch-tools.' }
    isOpen = true
    await refresh($)
    const placed = await $.ui.open({ id: PANE, title: 'Dev board', closeOnEscape: true })
    if (placed && placed.isPlaced === false) $.ui.toast('The dev board waits: ' + placed.reason)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })

  on('ui.close', async ($, e, next) => {
    if (e.id === PANE) isOpen = false
    return next(e)
  })

  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    isOpen = true                              // drawn means open, also after a reload reset the variable
    const { Box, Text, Button } = $.ui.resolve(e)
    const line = (row, key) => Text({
      key,
      wrap: row.wrap ? 'wrap' : 'truncate-end',
      ...(row.color ? { color: row.color } : {}),
      ...(row.bold ? { bold: true } : {}),
      ...(row.dim ? { dimColor: true } : {}),
      children: [row.text],
    })
    const head = [
      Box({
        key: 'top',
        flexDirection: 'row',
        columnGap: 2,
        children: [
          Box({ key: 't', flexShrink: 1, children: [Text({ key: 'read', dimColor: true, wrap: 'truncate-end',
            children: [data ? 'read ' + data.now + ' · every 5 s' : 'reading…'] })] }),
          Button({ key: 'close', label: 'Close', onPress: () => {
            isOpen = false                     // our own close does not come back through our ui.close hook
            return $.ui.close({ id: PANE })
          } }),
        ],
      }),
      ...(problem ? [Text({ key: 'problem', color: 'error', wrap: 'wrap', children: [problem] })] : []),
    ]
    const body = data ? blocks(data).map((b, i, all) => Box({
      key: b.key,
      flexDirection: 'column',
      ...(i < all.length - 1 ? { marginBottom: 1 } : {}),
      children: [
        Text({ key: 'h', bold: true, children: [b.heading] }),
        ...b.rows.map((row, j) => (row.end
          ? Box({
            key: 'r' + j,
            flexDirection: 'row',
            columnGap: 1,
            children: [
              Box({ key: 't', flexShrink: 1, children: [line(row, 'x')] }),
              Button({ key: 'end-' + row.end.pid, label: 'End', onPress: () => endSession($, row.end) }),
            ],
          })
          : line(row, 'r' + j))),
      ],
    })) : []
    return Box({ flexDirection: 'column', children: [...head, ...(body.length ? [Box({ key: 'gap', height: 1 })] : []), ...body] })
  })
}
