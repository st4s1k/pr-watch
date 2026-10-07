// How queue.log and the prompts name a commit and a folder.

// A sha as queue.log names it: its first 7 characters
export const short = (sha: string) => sha.slice(0, 7)

// A folder's name, as the prompts name it (../<name>): what follows its last /
export const nameOf = (dir: string) => dir.slice(dir.lastIndexOf('/') + 1)
