// The app's queue and bug runners build an item in a cloud session (cloud.ts; the maintainer, 2026-10-16: "yes" to
// building in the cloud until the included cloud credit ends). The session builds on cloud/<slug> from main (runner/
// prompt-cloud-app.md); its branch is taken into the build folder, moved onto the item before it, and comes back as a
// sha for the loop to ship as a READY. Pure: the runner's world is a BuildWorld.
import { cloudPrompt, inCloud, parkedSays } from './cloud.ts'
import type { BuildWorld } from './buildloop.ts'

// What the cloud build came to: a sha to ship, a sha to park with its words, or null: the item builds here (why is in
// queue.log). <base>: the item being shipped, or main; <list>: the lane's queue name (Queue, Bugs), for the cloud note
export type AppCloud = { sha: string } | { parked: string; sha: string } | null

export async function appCloud(w: BuildWorld, item: string, base: string, list: string): Promise<AppCloud> {
  const start = w.mainHead()                        // a commit on origin: <base> may be the local item being shipped
  const got = inCloud(w, item, (branch) => cloudPrompt(w.prompt(),
    w.cloudNote().replaceAll('{BASE}', start).replaceAll('{LIST}', list), branch, item), () => {})
  if (!got) return null
  const taken = w.takeCloud(got.branch, got.sha)
  w.dropCloud(got.branch, got.sha)                  // its commits are in ../pr-watch's objects: shipping and parking use them
  if (!taken) {
    w.say(`  could not take ${got.branch} into the build folder (see queue.log): the item builds here`)
    return null
  }
  const parked = parkedSays(w.subject(got.sha))
  if (parked) return { parked: `the cloud session says: ${parked}`, sha: got.sha }
  if (base === start) return { sha: got.sha }
  const moved = await w.replay(w.dev, got.sha, base, start)
  return moved ? { sha: moved } : { parked: 'it does not rebase onto the item before it', sha: got.sha }
}
