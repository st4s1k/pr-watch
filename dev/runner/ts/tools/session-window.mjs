// run-queue.sh session-window <pid> <label>: a runner's Claude session followed live in a Ghostty window of its own
// (the dev board window's Watch and Session; `run-queue.sh follow` shows it). The call is built from the pid's digits
// and the label's plain characters only.
import { spawnSync } from 'node:child_process'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '<pid> <label>',
  help: "a runner's Claude session followed in a Ghostty window of its own (the board window's Watch and Session).",
}

// The AppleScript that opens the window: `follow <pid> '<label>'` by run-queue.sh
export const sessionScript = (tools, pid, label) =>
  'tell application "Ghostty" to new window with configuration ' +
  `{command:"${tools}/run-queue.sh follow ${String(pid).replace(/\D/g, '')} '${String(label).replace(/[^\w .-]/g, '')}'"}`

export const main = (args) => {
  const ran = spawnSync('/usr/bin/osascript', ['-e', sessionScript(folders().t, args[0], args[1])], { encoding: 'utf8' })
  if (ran.status !== 0) throw new Error(ran.stderr.trim() || `exit ${ran.status}`)
}
