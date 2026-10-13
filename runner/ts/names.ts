// How queue.log and the prompts name a commit and a folder.

// A sha as queue.log names it: its first 7 characters
export const short = (sha: string) => sha.slice(0, 7)

// A folder's name, as the prompts name it (../<name>): what follows its last /
export const nameOf = (dir: string) => dir.slice(dir.lastIndexOf('/') + 1)
// A work folder as a session in the clone names it: ../pr-watch-work/<name> (the runner's fillPrompt puts the full
// path when PR_WATCH_WORK names another place)
export const shown = (dir: string) => '../pr-watch-work/' + nameOf(dir)
