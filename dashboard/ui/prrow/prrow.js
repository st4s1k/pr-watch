// ---------- a PR as one row of its band: what, why, when ----------
// Look A (mockups/redesign-rows, the maintainer 2026-10-08: "I'd go with A"): a band is one surface, its PRs rows split
// by a faint line, no coloured edge. Three columns: the title, its number "#97 ↗" in a column of its own after it, the
// repo, author and notes under the title; a mark and the state's words, the PR's facts under them (failing checks,
// conflicts, Stale main: plain words, never boxes); the time. The mark says whose move it is: an amber dot needs you, a
// blue dot is reviewing, a red diamond is for the author to fix, a hollow ring waits. What the row does below it (the
// review line, the bar) stays the card's. A long band shows each PR as one line of it (line()). The title is plain
// words: the PR's link is its number (mockups/carets, column A; the maintainer 2026-10-17: "the column should be after
// the title"), and a click anywhere on a row that opens or folds a card, its title too, does it, the caret before its
// title (ui/caret/). Its button (button()) lies behind its words, for the keys and a screen reader, as My PRs' did: no
// link sits inside a button. The page's esc.
const prRow = (() => {
  // a band's mark, by the PR's turn; the author's turn is red only while the author has something to fix
  const MARKS = {me: () => "you", ready: () => "you", reviewing: () => "run", queued: () => "idle", author: fix => fix ? "fix" : "idle",
    done: () => "idle", skipped: () => "idle"};
  const mark = (turn, fix) => (MARKS[turn] || MARKS.done)(fix);

  // a row's button, behind its words: it opens or folds the row's card (ui/minerow/, ui/bandfold/)
  const button = (pr, open) => `<button class="caret" aria-expanded="${open}" aria-label="${open ? "Fold" : "Open"} ${esc(pr.repo)} #${pr.number}"`
    + ` title="${open ? "Fold" : "Open"} this card"></button>`;

  // the PR's link: its number, then ↗; it opens GitHub
  const link = pr => `<span class="onum"><a class="pnum" href="${esc(pr.url)}" target="_blank" rel="noopener">#${pr.number} <span class="pout">↗</span></a></span>`;

  // "api · by Lena Kim" under the title, the login on hover; notes: HTML after it (" · review: auto")
  const byline = (pr, notes) => `<div class="byline"${pr.author ? ` title="${esc(pr.author)}"` : ""}><span class="repo">${esc(pr.repo)}</span>`
    + `${pr.author ? ' <span class="msep">·</span> by ' + esc(pr.authorName || pr.author) : ""}${notes}</div>`;

  // the state's words with the mark before them; tip: the words in full when they were cut
  const why = (words, tip = "") => `<div class="why"${tip ? ` title="${esc(tip)}"` : ""}><i class="mk" aria-hidden="true"></i>${words}</div>`;

  const tip = pr => `${pr.title}${pr.lines != null ? ` · ${pr.lines} lines` : ""}`;

  // pr: {repo, number, title, url, lines, author, authorName}; notes: the meta line's own words after the author
  // (HTML); state: why()'s, then the facts' HTML under it; time: the time column's HTML; lead: HTML before the title
  // (My PRs' caret, ui/minerow/)
  function html(pr, {kind, state, notes = "", time = "", lead = ""}) {
    return `<div class="prow"><div class="pwhat">${lead}<span class="title" title="${esc(tip(pr))}">${esc(pr.title)}</span>${link(pr)}${byline(pr, notes)}</div>`
      + `<div class="pstate m-${kind}">${state}</div><div class="ptime">${time}</div></div>`;
  }

  // a long band's line (ui/bandfold/): the card's own row cut to one line: the title, its number "#97 ↗" in a column
  // of its own (lined up down the page), the repo, the state's words with its mark, the time. card: the card's HTML, html()'s row in it, the card's id on its first
  // element. A click on the line opens the card, the caret before its title, so the state's link becomes plain
  // words; its one link is the PR's number. A review's slow, stuck or paused colour and a grey repo's stay
  function line(pr, card) {
    const top = parsed(card).content.firstElementChild, state = top.querySelector(".pstate"), why = state.querySelector(".why");
    why.querySelectorAll("a").forEach(a => a.replaceWith(...a.childNodes));
    const lock = top.querySelector(".lockbox"), tone = (lock ? [...lock.classList].filter(c => c !== "lockbox") : [])
      .concat(top.classList.contains("stale") ? ["stale"] : []).map(c => " " + c).join("");
    return `<div class="onerow${tone}" id="${esc(top.id)}" data-oneline="${esc(pr.repo)}#${pr.number}"`
      + ` title="${esc(tip(pr))}">${button(pr, false)}${caretUi.html(false)}<span class="otitle">${esc(pr.title)}</span>${link(pr)}<span class="orepo">${esc(pr.repo)}</span>`
      + `<div class="${state.className}">${why.outerHTML}</div><div class="ptime">${top.querySelector(".ptime").innerHTML}</div></div>`;
  }

  // a long band's card opened from its line (ui/bandfold/): a click on its row folds it again, the caret turned down
  // before its title. card: the card's HTML, html()'s row in it
  function opened(pr, card) {
    const box = parsed(card), row = box.content.querySelector(".prow");
    box.content.firstElementChild.classList.add("opened");
    row.insertAdjacentHTML("afterbegin", button(pr, true));
    row.querySelector(".pwhat").insertAdjacentHTML("afterbegin", caretUi.html(true));
    return box.innerHTML;
  }

  // words of el being selected: a drag across a title ends in a click, which then neither opens nor folds
  const selecting = el => { const s = getSelection(); return !!String(s) && el.contains(s.anchorNode); };

  function parsed(card) {                               // a card's HTML, to read and change
    const box = document.createElement("template");
    box.innerHTML = card;
    return box;
  }

  return {mark, why, html, line, opened, button, selecting};
})();
