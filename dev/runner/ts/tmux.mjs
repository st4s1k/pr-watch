// The runners' tmux sessions, for real: whether one runs, one started with its command, one ended; and whether a
// process runs whose command line matches (pgrep -f). Shared by the start and stop (controlworld.mjs, stopworld.mjs)
// and the watchdog (watchworld.mjs).
import { spawnSync } from 'node:child_process'

const tmux = (...args) => spawnSync('tmux', args, { stdio: 'ignore' }).status === 0

export const tmuxWorld = {
  has: (name) => tmux('has-session', '-t', name),
  start: (name, command) => {                       // started detached: the caller never waits
    tmux('new-session', '-d', '-s', name, command)
  },
  kill: (name) => {
    tmux('kill-session', '-t', name)
  },
  running: (pattern) => spawnSync('pgrep', ['-f', pattern], { stdio: 'ignore' }).status === 0,
}
