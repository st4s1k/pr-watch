// An item built in a cloud session, this Mac checking, merging and releasing it (the maintainer, 2026-10-16: "yes" to
// building in the cloud until the included cloud credit ends, November 5: the week's plan usage was at 91 %; a trial,
// one M build, took 49 min and $6 of the credit, the plan's week unmoved). With the lane's cloud setting on
// (run-queue.sh settings <lane> --cloud), the runner starts `claude --cloud "<task>"` in the clone: the cloud session
// builds the item on a branch cloud/<slug> from main and pushes only that branch (runner/prompt-cloud.md). The runner
// waits for the branch on origin (git ls-remote), at most CLOUD_WAIT; then the item goes on as a local build that ended
// READY: brought to main, checked in full here, merged and released, or parked. A cloud session that cannot start, or a
// branch that does not come in time: the item builds here as before, queue.log says why in one line. Pure: the
// runner's world comes in as a CloudWorld, the real one in cloudworld.mjs.
import { freeName, short } from './names.ts'
import type { WaitsWorld } from './waits.ts'

export const CLOUD_WAIT = 3 * 3600                  // seconds a cloud session has to push its branch (the trial's M:
                                                    // 49 min)
export const CLOUD_LOOK = 120                       // seconds between two looks for it

export type CloudWorld = Pick<WaitsWorld, 'say' | 'sleep'> & {
  cloudOn(): boolean                                // the lane's cloud setting (settings <lane> --cloud)
  agyOn(): boolean                                  // the lane runs on Antigravity (settings <lane> --source): the usage
                                                    // gate is not asked, its builds spend none of the Claude week
  cloudNote(): string                               // runner/prompt-cloud.md
  startCloud(task: string): Started                 // claude --cloud <task> in the clone
  remoteSha(branch: string): string                 // git ls-remote origin <branch>: its sha, '' when none
  takeCloud(cloud: string, sha: string): boolean    // the item's worktree branch at <sha> of origin's <cloud>: false
                                                    // when git failed
  dropCloud(cloud: string, sha: string): void       // origin's <cloud> deleted while it is still at <sha> (its commits
                                                    // are on the item's branch)
}

// A cloud session started: its link (https://claude.ai/code/session_…), or '' and why not
export type Started = { link: string; why: string }

// What a cloud build came to: its branch on origin, its commit and its session's link; null: build here
export type FromCloud = { branch: string; sha: string; link: string } | null

const LINK = /https:\/\/claude\.ai\/code\/session_[\w-]+/

// What `claude --cloud` printed, read: "Created cloud session: …" and the session's link, whatever its exit status (a
// link is a session that runs: never a second build here); no link, the first line that says something, or its exit
// status
export function startedOf(out: string, status: number | null): Started {
  const link = LINK.exec(out)?.[0] ?? ''
  if (link) return { link, why: '' }
  const said = out.split('\n').map((l) => l.trim()).find(Boolean) ?? ''
  return { link: '', why: (said || `claude --cloud exited ${status ?? 'by a signal'}`).slice(0, 160) }
}

// cloud/<slug>, or cloud/<slug>-2, -3 … when origin has that branch already (an earlier try's)
export const cloudBranch = (w: Pick<CloudWorld, 'remoteSha'>, title: string) =>
  freeName('cloud', title, (b) => !!w.remoteSha(b))

// The cloud session's task: the lane's build prompt (its {TOOLS}, the Mac's live folder, is not in the cloud), the
// cloud's note with its branch, then the item
export const cloudPrompt = (prompt: string, note: string, branch: string, item: string) =>
  `${prompt.replace(/\n+$/, '').replaceAll('{TOOLS}', "the Mac's live folder")}\n\n` +
  `${note.replace(/\n+$/, '').replaceAll('{BRANCH}', branch)}\n\nYour item: ${item}`

// A cloud session that parked pushes one commit whose title says so (prompt-cloud.md): its words, '' when it did not
export const parkedSays = (subject: string) =>
  /^PARKED\b/.test(subject) ? subject.replace(/^PARKED:?\s*/, '') || 'it parked, no reason given' : ''

// The item built in a cloud session: started, then its branch waited for. <shown>: the session's link, for the board's
// In flight. Null when it builds here, why said in one line
export function inCloud(w: CloudWorld, item: string, task: (branch: string) => string,
  shown: (link: string) => void): FromCloud {
  const branch = cloudBranch(w, item)
  const started = w.startCloud(task(branch))
  if (!started.link) {
    w.say(`  no cloud session (${started.why}): the item builds here`)
    return null
  }
  w.say(`  building in the cloud: ${started.link} (its branch: ${branch})`)
  shown(started.link)
  for (let waited = 0; waited < CLOUD_WAIT; waited += CLOUD_LOOK) {
    w.sleep(CLOUD_LOOK)
    const sha = w.remoteSha(branch)
    if (sha) {
      w.say(`  the cloud session pushed ${branch} at ${short(sha)}`)
      return { branch, sha, link: started.link }
    }
  }
  w.say(`  the cloud session's branch ${branch} did not come in ${CLOUD_WAIT / 3600} h: the item builds here`)
  return null
}
