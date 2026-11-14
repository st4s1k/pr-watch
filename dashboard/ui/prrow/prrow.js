// ---------- a PR as one row of its band: what, why, when ----------
// My PRs' card (html()) is look A (mockups/redesign-rows). Others' PRs (row()) are two lines like GitHub's
// (mockups/review-rows-github, panel A): the mark, the title, the checks mark, the ⋯ menu; under it, muted, repo #number
// · by author · age · the state's words in the state's colour. The mark says whose move it is: an amber dot needs you, a
// blue dot is reviewing, a red diamond is for the author to fix, a hollow ring waits. Author's turn, Reviewing now, Queued,
// Quiet and Not reviewed show each PR closed (line()) until a click opens it (opened()). A row's button lies behind its words, for the keys and a screen reader:
// no link sits inside a button. common.js's esc and ICON, and caretUi (ui/caret/).
const prRow = (() => {
  // a band's mark, by the PR's turn; the author's turn is red only while the author has something to fix
  const MARKS = {me: () => "you", ready: () => "you", reviewing: () => "run", queued: () => "idle", author: fix => fix ? "fix" : "idle",
    done: () => "idle", skipped: () => "idle"};
  const mark = (turn, fix) => (MARKS[turn] || MARKS.done)(fix);

  // a row's button, behind its words: it opens or folds the row's card (ui/minerow/, ui/bandfold/)
  const button = (pr, open) => `<button class="caret" aria-expanded="${open}" aria-label="${open ? "Fold" : "Open"} ${esc(pr.repo)} #${pr.number}"></button>`;

  // the PR's link: its number, then ↗; it opens GitHub
  const link = pr => `<span class="onum"><a class="pnum" href="${esc(pr.url)}" target="_blank" rel="noopener">#${pr.number} <span class="pout">↗</span></a></span>`;

  // "api · by Lena Kim" under the title, the login on hover; notes: HTML after it (" · review: auto")
  const byline = (pr, notes) => `<div class="byline"${pr.author ? ` title="${esc(pr.author)}"` : ""}><span class="repo">${esc(pr.repo)}</span>`
    + `${pr.author ? ' <span class="msep">·</span> by ' + esc(pr.authorName || pr.author) : ""}${notes}</div>`;

  // the state's words with the mark before them; tip: the words in full when they were cut
  const why = (words, tip = "") => `<div class="why"${tip ? ` title="${esc(tip)}"` : ""}><i class="mk" aria-hidden="true"></i>${words}</div>`;

  const tip = pr => `${pr.title}${pr.lines != null ? ` · ${pr.lines} lines` : ""}`;

  // the mark after the title: ✓ green, × red; none while checks run
  const CHECKS = {green: ["ok", "Checks passed", "check"], red: ["bad", "Checks failed", "cross"]};
  const checks = pr => { const c = CHECKS[(pr.ci || {}).state]; return c ? `<span class="chk ${c[0]}" title="${c[1]}">${ICON[c[2]]}</span>` : ""; };

  // an others' PR as two lines. pr: as html()'s; kind: mark()'s; words: the state's words (HTML), tip: them in full;
  // time: the age's HTML; stages: the Stages button's HTML (ui/statemap/), at the byline's right end; menu: cardBar.menu()'s;
  // tag: HTML after the title (ui/nextround/'s New button)
  function row(pr, {kind, words, tip: full = "", time = "", stages = "", menu = "", tag = ""}) {
    const by = pr.author ? ` · <span title="${esc(pr.author)}">by ${esc(pr.authorName || pr.author)}</span>` : "";
    return `<div class="grow m-${kind}"><i class="mk" aria-hidden="true"></i><div class="gmain"><div class="gl1">`
      + `<span class="title" data-pop="${esc(tip(pr))}">${esc(pr.title)}</span>${tag}${checks(pr)}${menu}</div>`
      + `<div class="byline"><span class="gmeta"><span class="repo">${esc(pr.repo)}</span> <a class="pnum" href="${esc(pr.url)}" target="_blank" rel="noopener">#${pr.number}</a>`
      + `${by}${time ? " · " + time : ""} · <span class="gst"${full ? ` title="${esc(full)}"` : ""}>${words}</span></span>${stages}</div></div></div>`;
  }

  // pr: {repo, number, title, url, lines, author, authorName}; notes: the meta line's own words after the author
  // (HTML); state: why()'s, then the facts' HTML under it; time: the time column's HTML; lead: HTML before the title
  // (My PRs' caret, ui/minerow/); number: the PR's link's HTML, "" on a ticket's card (ui/groupcard/)
  function html(pr, {kind, state, notes = "", time = "", lead = "", number = link(pr)}) {
    return `<div class="prow"><div class="pwhat">${lead}<span class="title" data-pop="${esc(tip(pr))}">${esc(pr.title)}</span>${number}${byline(pr, notes)}</div>`
      + `<div class="pstate m-${kind}">${state}</div><div class="ptime">${time}</div></div>`;
  }

  // a card with nothing under its row: no chevron, no button, nothing to open
  const bare = card => { const top = parsed(card).content.firstElementChild; return [...top.children].every(el => el.matches(".grow") || !el.innerHTML.trim()); };

  // a band's closed row (ui/bandfold/): the card's own row with the caret before its mark; the state's link becomes plain
  // words, its one link the PR's number; a review's slow, stuck or paused colour and a grey repo's stay. A bare card's
  // row keeps the caret's column, empty, and is no button
  function line(pr, card) {
    const top = parsed(card).content.firstElementChild, head = top.querySelector(".grow"), empty = bare(card);
    head.querySelectorAll(".gst a").forEach(a => a.replaceWith(...a.childNodes));
    head.querySelector(":scope > .mk").insertAdjacentHTML("beforebegin", empty ? '<span class="fcaret none" aria-hidden="true"></span>' : caretUi.html(false));
    const lock = top.querySelector(".lockbox"), tone = (lock ? [...lock.classList].filter(c => c !== "lockbox") : [])
      .concat(top.classList.contains("stale") ? ["stale"] : []).map(c => " " + c).join("");
    return `<div class="onerow${tone}" id="${esc(top.id)}"${empty ? "" : ` data-oneline="${esc(pr.repo)}#${pr.number}"`}>`
      + `${empty ? "" : button(pr, false)}${head.outerHTML}</div>`;
  }

  // a card opened from its row (ui/bandfold/): a click on its row folds it again
  function opened(pr, card) {
    const box = parsed(card), head = box.content.querySelector(".grow");
    box.content.firstElementChild.classList.add("opened");
    head.insertAdjacentHTML("afterbegin", button(pr, true));
    head.querySelector(":scope > .mk").insertAdjacentHTML("beforebegin", caretUi.html(true));
    return box.innerHTML;
  }

  // words of el being selected: a drag across a title ends in a click, which then neither opens nor folds
  const selecting = el => { const s = getSelection(); return !!String(s) && el.contains(s.anchorNode); };

  function parsed(card) {                               // a card's HTML, to read and change
    const box = document.createElement("template");
    box.innerHTML = card;
    return box;
  }

  return {mark, why, html, row, line, bare, opened, button, selecting, tip};
})();
