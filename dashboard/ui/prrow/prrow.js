// ---------- a PR as one row of its band: what, why, when ----------
// Look A (mockups/redesign-rows, the maintainer 2026-10-08: "I'd go with A"): a band is one surface, its PRs rows split
// by a faint line, no coloured edge. Three columns: the title with its repo, number, author and notes under it; a mark
// and the state's words, the PR's facts under them (failing checks, conflicts, Stale main: plain words, never boxes);
// the time. The mark says whose move it is: an amber dot needs you, a blue dot is reviewing, a red diamond is for the
// author to fix, a hollow ring waits. What the row does below it (the stage line, the bar) stays the card's. The
// page's esc.
const prRow = (() => {
  // a band's mark, by the PR's turn; the author's turn is red only while the author has something to fix
  const MARKS = {me: () => "you", ready: () => "you", reviewing: () => "run", author: fix => fix ? "fix" : "idle",
    done: () => "idle", skipped: () => "idle"};
  const mark = (turn, fix) => (MARKS[turn] || MARKS.done)(fix);

  // "api #215 by Lena Kim" under the title, the login on hover; notes: HTML after it ("· review: auto")
  const byline = (pr, notes) => `<div class="byline"${pr.author ? ` title="${esc(pr.author)}"` : ""}><span class="repo">${esc(pr.repo)}</span>`
    + ` #${pr.number}${pr.author ? " by " + esc(pr.authorName || pr.author) : ""}${notes}</div>`;

  // the state's words with the mark before them; tip: the words in full when they were cut
  const why = (words, tip = "") => `<div class="why"${tip ? ` title="${esc(tip)}"` : ""}><i class="mk" aria-hidden="true"></i>${words}</div>`;

  // pr: {repo, number, title, url, lines, author, authorName}; notes: the meta line's own words after the author
  // (HTML); state: why()'s, then the facts' HTML under it; time: the time column's HTML
  function html(pr, {kind, state, notes = "", time = ""}) {
    const tip = `${pr.title}${pr.lines != null ? ` · ${pr.lines} lines` : ""}`;
    return `<div class="prow"><div class="pwhat"><a class="title" href="${esc(pr.url)}" target="_blank" rel="noopener"`
      + ` title="${esc(tip)}">${esc(pr.title)}</a>${byline(pr, notes)}</div>`
      + `<div class="pstate m-${kind}">${state}</div><div class="ptime">${time}</div></div>`;
  }

  return {mark, why, html};
})();
