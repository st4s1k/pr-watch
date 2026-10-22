// ---------- A PR of yours keeps one commit: more says so on its My PRs card (bin/cards/minecommits.py: the card's "commits") ----------
// "2 commits: fold them into one", in amber, under the byline. One commit, or a count not read yet: no line. The page's
// esc.
const oneCommit = {line: pr => pr.commits > 1
  ? `<div class="onecommit">${esc(`${pr.commits} commits: fold them into one`)}</div>` : ""};
