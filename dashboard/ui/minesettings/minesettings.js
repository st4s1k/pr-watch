// ---------- Settings › My PRs: its row of the page's FIELDS table ----------
// FIELDS: how Merge merges (bin/automerge/), as [key, label, kind, help, section]; checked as you type and by Save
// with the rules the server sends. The switches of My PRs are in Settings › Automation (ui/automation/).
const mineSettings = (() => {
  const FIELDS = [
    ["auto_merge.method", "Merge my PRs with", "select", "How Merge, the last switch of My PRs' flow, merges a PR of yours into main once it is approved and green: Squash (the default: one commit), Merge commit or Rebase. The repo must allow it on GitHub; one it refuses says why on the PR's card.", "mine"],
  ];
  return {FIELDS};
})();
