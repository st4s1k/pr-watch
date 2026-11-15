// ---------- My PRs: a private review's findings on its card, critical first ----------
// An opened card's Not ready fold lists each as a row (ui/mineopen/: its severity, title and where); prw draws what an
// open finding opens to (crates/features/cards/src/mineopens.rs, drawn by templates/mine_body.html): what is wrong in
// full and where its debate stands, its owner, its newest 3 replies, then one row (where, Send to my session, its mark,
// Copy as prompt) and the fix behind a blue › with words. This part keeps what the page still draws of a finding: a
// settled one opened, settled() (the Settled fold, ui/mineopen/): what it found, how it was settled (green when
// fixed), where, its replies behind a fold; the Review part's fold: the review's summary, the ticket's criteria
// (criteriaUi) and what the head fixed, per file (a long fix folds: foldUi); the marks, Copy as prompt's text and the
// fold toggles (bind(): prw keeps a fix's, data-mine-part). The page's esc, when, ICON, threadUi and LOCAL_PAGE.
const findingsUi = (() => {
  const placeOf = f => f.where ? `@${f.where}` : f.file || "";   // a finding about the PR's description or title: under it, not a file
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const critical = f => f.severity === "critical";
  const ordered = all => [...all.filter(critical), ...all.filter(f => !critical(f))];   // critical first, else as found
  const settleOf = (pr, f) => ((pr.settle || {}).findings || {})[f.id];   // bin/settle/words.py line()
  const isCall = (pr, f) => (settleOf(pr, f) || {}).kind === "call";   // gone to you: its row starts open, under You
  const SETTLES = ["done", "not relevant", "left as is"];   // the marks the box always lists; another one the finding holds (fixed locally) is listed too
  const marks = (pr, f) => {                            // the box (ui/dropdown/): a finding gone to you also takes either side's fix
    const call = isCall(pr, f);
    return [["", call ? "Your call" : "Open"], ...call ? [["pick:review", "The review's fix"], ["pick:session",
      `${threadUi.sessionName(pr)}'s fix`]] : [], ["done", "Done"], ...f.mark && !SETTLES.includes(f.mark) ? [[f.mark,
      f.mark[0].toUpperCase() + f.mark.slice(1)]] : [], ["not relevant", "Not relevant"], ["left as is", "Left as is"]];
  };
  const settles = value => !!value && !value.startsWith("pick:");   // a mark; a pick of a fix keeps the finding open
  const fallbackText = f => f.fallback ? `\n\nFallback, which leaves open ${f.stays || ""}:\n${f.fallback.trimEnd()}` : "";   // Copy as prompt's

  const fixedShown = new Set();                           // "api#199 <head>": its Fixed since list opened; a new head starts folded
  const chosen = new Map();                             // "replies api#199 f1" → open: your click, kept through a redraw
  function place(pr, f) {                               // where in full: "src/retry.py:48", "description", on GitHub
    if (f.where || !f.file) return `<a class="fline" href="${esc(pr.url)}" target="_blank" rel="noopener" title="The PR on GitHub">${esc(f.where || "the PR")}</a>`;
    return `<a class="fline" href="${esc(f.link || pr.url)}" target="_blank" rel="noopener" title="${esc(f.file)}${f.line
      ? `, line ${f.line}, on GitHub at the head reviewed` : ""}">${esc(f.file)}${f.line ? `:${f.line}` : ""}</a>`;
  }
  // an opened item's row (a teammate's comment's too): where and Send at the left, its menu and Copy at the right
  const side = (where, send, menu, copy, id = "") => `<div class="fside"${id ? ` id="${esc(id)}"` : ""}>${where}${send}<span class="fend">${menu}${copy}</span></div>`;
  const markBox = (pr, f) => dropdown.box(dropdown.pairs(marks(pr, f)), f.mark || "",   // its status, in the row's end
    `data-mark="${esc(keyOf(pr))}" data-id="${esc(f.id)}" aria-label="Mark this finding"`, "mark");
  const copyButton = (pr, f) => `<button class="linkbtn" data-copy="${esc(keyOf(pr))}" data-copy-id="${
    esc(f.id)}" title="The finding as text, to paste into a session open in this repo">Copy as prompt${ICON.robot}</button>`;
  const sideId = (pr, f) => `fside-${pr.repo}-${pr.number}-${f.id}`;

  const FIXED = ["fixed", "done", "fixed locally"];     // a mark that says the finding is dealt with: its settle line is green
  function settled(pr, f, v = ownerUi.view()) {                             // a settled finding opened: what it found, how it was settled, where, its replies
    const key = keyOf(pr), said = ((pr.thread || {}).threads || {})[f.id] || [], fold = `replies ${key} ${f.id}`;
    const how = (settleOf(pr, f) || {}).text || f.why || `Marked ${f.mark}`;
    return `<div class="finding fsettled marked${FIXED.includes(f.mark) ? " fixed" : ""}" id="finding-${esc(pr.repo)}-${pr.number}-${esc(f.id)}">`
      + `<div class="flab">What it found</div><div class="fproblem">${esc(f.problem)}</div>`
      + `<div class="flab">How it was settled</div><div class="fhow">${esc(how)}</div>`
      + `<div class="flab">Where</div><div class="fwhere">${place(pr, f)}</div>`
      + (said.length ? `<details class="ffold" data-ffold="${esc(fold)}"${chosen.get(fold) ? " open" : ""}><summary>${said.length} repl${
        said.length === 1 ? "y" : "ies"}</summary>${threadUi.thread(pr.thread, f.id, v.when, key)}</details>` : "")
      + side("", "", markBox(pr, f), copyButton(pr, f), sideId(pr, f)) + "</div>";
  }

  const left = pr => (pr.review.findings || []).filter(f => !f.mark).length;   // the open ones

  function fixedList(pr) {                              // what the head fixed, per file, muted, a check before each
    const r = pr.review, key = keyOf(pr), fixed = r.previousHead ? r.fixed || [] : [];
    if (!fixed.length) return "";
    const fileLink = f => f.link ? f.link.replace(/#L\d+$/, "") : pr.url;
    const fileHead = (file, item) => {                  // the folder muted before the name, both wrapping anywhere
      if (file.startsWith("@")) return `<div class="ffile"><a href="${esc(pr.url)}" target="_blank" rel="noopener" title="The PR on GitHub">The PR ${esc(file.slice(1))}</a></div>`;
      const cut = file.lastIndexOf("/") + 1;
      return `<div class="ffile">${file ? `<a href="${esc(fileLink(item))}" target="_blank" rel="noopener" title="${esc(file)}">${cut
        ? `<span class="fdir">${esc(file.slice(0, cut))}</span>` : ""}<span class="fname">${esc(file.slice(cut))}</span></a>` : "The PR"}</div>`;
    };
    let html = `<details class="fixedlist" data-fixed="${esc(key)} ${esc(r.head)}"${fixedShown.has(`${key} ${r.head}`) ? " open" : ""}><summary>Fixed since ${esc(String(r.previousHead).slice(0, 7))}: ${fixed.length}</summary>`;
    for (const file of [...new Set(fixed.map(placeOf))]) {
      const items = fixed.filter(f => placeOf(f) === file);
      html += fileHead(file, items[0]) + items.map(f => `<div class="ffix">${ICON.check}${f.line ? f.link
        ? `<a class="fline" href="${esc(f.link)}" target="_blank" rel="noopener" title="This line on GitHub, at the last head that named it">L${f.line}</a>`
        : `<span class="fline">L${f.line}</span>` : ""}<span class="fproblem">${esc(f.problem)}</span></div>`).join("");
    }
    return html + "</details>";
  }

  function review(pr) {                                 // the Review part's fold: the summary, the criteria, the fixed ones
    const r = pr.review, inner = (r.summary ? `<div class="fhead">${esc(r.summary)}</div>` : "") + criteriaUi.html(pr) + fixedList(pr);
    return inner ? `<div class="freview">${inner}</div>` : "";   // Copy all: in the card's bar
  }

  function bind(root) {                                 // after the cards are drawn: a fold stays as you left it; opened,
    root.querySelectorAll("details[data-ffold]").forEach(d => d.ontoggle = () => {   // its long fix is measured and cut
      chosen.set(d.dataset.ffold, d.open);
      if (d.open) foldUi.bind(d);
    });
    root.querySelectorAll("details[data-fixed]").forEach(d => d.ontoggle = () =>   // a status read draws it again: it stays as you left it
      d.open ? fixedShown.add(d.dataset.fixed) : fixedShown.delete(d.dataset.fixed));
  }

  return {settled, side, ordered, isCall, left, review, bind, settles, fallbackText};
})();
