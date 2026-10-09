// ---------- a PR as one row of its band: what, why, when ----------
// Look A (mockups/redesign-rows, the maintainer 2026-10-08: "I'd go with A"): a band is one surface, its PRs rows split
// by a faint line, no coloured edge. Three columns: the title with its repo, number, author and notes under it; a mark
// and the state's words, the PR's facts under them (failing checks, conflicts, Stale main: plain words, never boxes);
// the time. The mark says whose move it is: an amber dot needs you, a blue dot is reviewing, a red diamond is for the
// author to fix, a hollow ring waits. What the row does below it (the review line, the bar) stays the card's. A long
// band shows each PR as one line of it (line()). The page's esc.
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

  const tip = pr => `${pr.title}${pr.lines != null ? ` · ${pr.lines} lines` : ""}`;

  // pr: {repo, number, title, url, lines, author, authorName}; notes: the meta line's own words after the author
  // (HTML); state: why()'s, then the facts' HTML under it; time: the time column's HTML; lead: HTML before the title
  // (My PRs' ›, ui/minerow/)
  function html(pr, {kind, state, notes = "", time = "", lead = ""}) {
    return `<div class="prow"><div class="pwhat">${lead}<a class="title" href="${esc(pr.url)}" target="_blank" rel="noopener"`
      + ` title="${esc(tip(pr))}">${esc(pr.title)}</a>${byline(pr, notes)}</div>`
      + `<div class="pstate m-${kind}">${state}</div><div class="ptime">${time}</div></div>`;
  }

  // a long band's line (ui/bandfold/): the card's own row cut to one line, the title, the repo and number, the
  // state's words with its mark, the time. card: the card's HTML, html()'s row in it, the card's id on its first
  // element. The line is one button (it opens the card), so the state's link becomes plain words; a review's
  // slow, stuck or paused colour and a grey repo's stay
  function line(pr, card) {
    const box = document.createElement("template");
    box.innerHTML = card;
    const top = box.content.firstElementChild, state = top.querySelector(".pstate"), why = state.querySelector(".why");
    why.querySelectorAll("a").forEach(a => a.replaceWith(...a.childNodes));
    const lock = top.querySelector(".lockbox"), tone = (lock ? [...lock.classList].filter(c => c !== "lockbox") : [])
      .concat(top.classList.contains("stale") ? ["stale"] : []).map(c => " " + c).join("");
    return `<div class="onerow${tone}" id="${esc(top.id)}" role="button" tabindex="0" data-oneline="${esc(pr.repo)}#${pr.number}"`
      + ` title="${esc(tip(pr))}"><span class="otitle">${esc(pr.title)}</span><span class="onum"><b>${esc(pr.repo)}</b><span>#${pr.number}</span></span>`
      + `<div class="${state.className}">${why.outerHTML}</div><div class="ptime">${top.querySelector(".ptime").innerHTML}</div></div>`;
  }

  return {mark, why, html, line};
})();
