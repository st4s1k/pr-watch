// The feature runner held by the Bugs-first rule (the maintainer, 2026-10-26: "no release and new feature untill bug
// queue is empty"): the same words in the heading, NOW, IN FLIGHT and the queue (2026-10-27: not an old gate pause)
export const bugsWait = (n: number) => `waits for Bugs (${n})`
