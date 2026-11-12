// How a plan file's name comes from an item's title.

// A branch name's part from an item's title: "the-runner-in-typescript-step-7-the-buil"
export const slugOf = (title: string) =>
  title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-/, '').slice(0, 40).replace(/-$/, '')   // runs of - are one - by now
