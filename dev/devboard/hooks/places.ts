// Where the board runs: a pr-watch clone and any folder under it (bin/, dev/runner/), so a session whose folder drifted
// into one still has /devboard (seen 2026-10-10; the maintainer, 2026-10-13: "I think your picks are reasonable"). The
// clone is found from the session's folder, never from one Mac's paths (the maintainer, 2026-10-13: "I want to be able
// to continue development from any github host or machine"): the nearest folder up that holds dev/run-queue.sh and a
// .git folder of its own. Its work folders (pr-watch-work/dev, bugs, tools ...) are worktrees of it, whose .git is a
// file: they stay out.

// What is at a path: 'file', 'dir', 'other', or null when nothing is
export type KindOf = (path: string) => Promise<'file' | 'dir' | 'other' | null>

// The tools root (<clone>/dev) of the clone the folder <cwd> is in; '' when it is in none
export async function toolsOf(kind: KindOf, cwd: string) {
  for (let folder = cwd.replace(/\/+$/, ''); folder.startsWith('/'); folder = folder.slice(0, folder.lastIndexOf('/'))) {
    if (await kind(folder + '/dev/run-queue.sh') === 'file' && await kind(folder + '/.git') === 'dir') return folder + '/dev'
  }
  return ''
}
