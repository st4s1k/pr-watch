// The cloud build's world (runner/ts/cloud.ts), read and written for real: the lane's cloud setting
// (runner/settings.py <lane> --cloud), runner/prompt-cloud.md, `claude --cloud` in the clone, the cloud's branch on
// origin (git ls-remote), taken into the item's branch and deleted from origin once landed or parked.
import { spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { startedOf } from './cloud.ts'
import { git, gitOk, ownEnv, python, quietGit, readText } from './world.mjs'

const START_WAIT = 300                              // seconds `claude --cloud` has to say its session

// The CloudWorld of runner/ts/cloud.ts, and the git that takes a cloud branch in: <repo> the clone, <wt> the item's
// worktree
export function cloudWorld(f, repo, wt) {
  return {
    cloudOn: () => python(join(f.t, 'runner', 'settings.py'), f.lane, '--cloud').out.trim() === 'on',
    cloudNote: () => readText(join(f.t, 'runner', 'prompt-cloud.md')),
    startCloud: (task) => {
      const ran = spawnSync('claude', ['--cloud', task], { cwd: repo, encoding: 'utf8', env: ownEnv(),
        timeout: START_WAIT * 1000, stdio: ['ignore', 'pipe', 'pipe'] })
      const started = startedOf(`${ran.stdout ?? ''}\n${ran.stderr ?? ''}`, ran.status)   // a link, then a timeout: runs
      return started.link || !ran.error ? started : { link: '', why: `claude --cloud: ${ran.error.message}` }
    },
    remoteSha: (branch) => (git(repo, 'ls-remote', 'origin', `refs/heads/${branch}`).stdout ?? '').split(/\s/)[0] ?? '',
    takeCloud: (cloud, sha) => gitOk(wt, 'fetch', '-q', 'origin', cloud) && gitOk(wt, 'reset', '-q', '--hard', sha),
    dropCloud: (cloud, sha) => {                     // a push after <sha> keeps it
      quietGit(repo, 'push', '-q', `--force-with-lease=refs/heads/${cloud}:${sha}`, 'origin', `:refs/heads/${cloud}`)
    },
  }
}
