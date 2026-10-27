// How queue.log and the prompts name a commit and a folder.

// A sha as queue.log names it: its first 7 characters
export const short = (sha: string) => sha.slice(0, 7)

// A branch name's part from an item's title: "the-runner-in-typescript-step-7-the-buil"
export const slugOf = (title: string) =>
  title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+/, '').slice(0, 40).replace(/-+$/, '')

// Where a build writes its item's whole new text (a part built): <state>/items/<lane>-<slug of title>.item
export const partFile = (state: string, lane: string, title: string) => `${state}/items/${lane}-${slugOf(title)}.item`

// <prefix>/<slug of title>, or -2, -3 … after it while <taken> says that name is taken (a parked item's branch, an
// earlier cloud try's)
export function freeName(prefix: string, title: string, taken: (name: string) => boolean) {
  const name = `${prefix}/${slugOf(title)}`
  let free = name
  for (let n = 2; taken(free); n++) free = `${name}-${n}`
  return free
}

// A folder's name, as the prompts name it (../<name>): what follows its last /
export const nameOf = (dir: string) => dir.slice(dir.lastIndexOf('/') + 1)
// A work folder as a session in the clone names it: ../pr-watch-work/<name> (the runner's fillPrompt puts the full
// path when PR_WATCH_WORK names another place)
export const shown = (dir: string) => '../pr-watch-work/' + nameOf(dir)

// A folder without the slashes at its end
export const trimSlashes = (folder: string) => {
  let end = folder.length
  while (end > 0 && folder[end - 1] === '/') end--
  return folder.slice(0, end)
}

// A folder's last name, as Python's os.path.basename of its absolute path (the caller makes it absolute)
export const lastName = (folder: string) => nameOf(trimSlashes(folder))
