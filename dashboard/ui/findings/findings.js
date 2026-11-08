// ---------- My PRs: a private review's findings on its card, critical first ----------
// An opened card's Not ready fold lists each as a row (ui/mineopen/: its severity, title and where); the row opens to it
// (one(), specs/mycard-owners.md, part 3): what is wrong in full and where its debate stands (pr.settle), its owner
// (ui/owner/: who is on it and since when), its thread's newest 3 replies (threadUi), then one row: where (the file
// and line on GitHub), Send to my session, its mark and Copy as prompt; last the fix, or the suggested words for the
// PR's description, behind a blue › with words. Each fold stays as you left it; the fix of one that waits for your
// call starts open: its box settles it with either side's fix. A settled one opens to settled() instead (the Settled
// fold, ui/mineopen/): what it found, how it was settled (green when fixed), where, its replies behind a fold. The Review part's fold takes the review's summary, the
// ticket's criteria (criteriaUi) and what the head fixed, per file; a long fix folds (foldUi). The page's esc, when,
// ICON, threadUi, LOCAL_PAGE and fixedShown.
const findingsUi = (() => {
  const placeOf = f => f.where ? `@${f.where}` : f.file || "";   // a finding about the PR's description or title: under it, not a file
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const critical = f => f.severity === "critical";
  const ordered = all => [...all.filter(critical), ...all.filter(f => !critical(f))];   // critical first, else as found
  const word = open => {                                // the card's word for the open ones: "2 findings · 1 critical"
    const n = open.filter(critical).length;
    return `${open.length} finding${open.length === 1 ? "" : "s"}${n ? ` · ${n} critical` : ""}`;
  };
  const settleOf = (pr, f) => ((pr.settle || {}).findings || {})[f.id];   // bin/settle/words.py line()
  const isCall = (pr, f) => (settleOf(pr, f) || {}).kind === "call";   // gone to you: its row starts open, under You
  const sessionBy = pr => (t => t.name && t.session ? sessionLink.text({id: t.session, name: t.name}) : esc(threadUi.sessionName(pr)))((pr.thread || {}).tell || {});   // the told session's link
  function settleLine(pr, f) {                          // its state; "your call": both positions, one line each
    const s = settleOf(pr, f);
    if (!s) return f.why ? `<span class="fwhy">${esc(f.why)}</span>` : "";
    return `<span class="fsettle fs-${esc(s.kind)}">${esc(s.text)}</span>${s.kind === "call" ? `<span class="fpos">review: ${
      esc(s.review)}</span><span class="fpos">${sessionBy(pr)}: ${esc(s.session)}</span>` : ""}`;
  }
  const SETTLES = ["done", "not relevant", "left as is"];   // the marks the box always lists; another one the finding holds (fixed locally) is listed too
  const marks = (pr, f) => {                            // the box (ui/dropdown/): a finding gone to you also takes either side's fix
    const call = isCall(pr, f);
    return [["", call ? "Your call" : "Open"], ...call ? [["pick:review", "The review's fix"], ["pick:session",
      `${threadUi.sessionName(pr)}'s fix`]] : [], ["done", "Done"], ...f.mark && !SETTLES.includes(f.mark) ? [[f.mark,
      f.mark[0].toUpperCase() + f.mark.slice(1)]] : [], ["not relevant", "Not relevant"], ["left as is", "Left as is"]];
  };
  const top = (pr, left) => (pr.settle || {}).top || (left.length ? word(left) : "all agreed · ready to push");   // the card's first line
  const settles = value => !!value && !value.startsWith("pick:");   // a mark; a pick of a fix keeps the finding open
  const fallbackText = f => f.fallback ? `\n\nFallback, which leaves open ${f.stays || ""}:\n${f.fallback.trimEnd()}` : "";   // Copy as prompt's

  const chosen = new Map();                             // "api#199 <head> f1" → open: your click, kept through a redraw
  const foldWords = f => f.where ? "The suggested words" : "The fix";   // what its fold opens to
  function place(pr, f) {                               // where in full: "src/retry.py:48", "description", on GitHub
    if (f.where || !f.file) return `<a class="fline" href="${esc(pr.url)}" target="_blank" rel="noopener" title="The PR on GitHub">${esc(f.where || "the PR")}</a>`;
    return `<a class="fline" href="${esc(f.link || pr.url)}" target="_blank" rel="noopener" title="${esc(f.file)}${f.line
      ? `, line ${f.line}, on GitHub at the head reviewed` : ""}">${esc(f.file)}${f.line ? `:${f.line}` : ""}</a>`;
  }
  // an opened item's row (a teammate's comment's too): where and Send at the left, its menu and Copy at the right
  const side = (where, send, menu, copy, id = "") => `<div class="fside"${id ? ` id="${esc(id)}"` : ""}>${where}${send}<span class="fend">${menu}${copy}</span></div>`;
  function fix(pr, f, fold) {                           // the fix and its fallback, behind their fold; none: no fold
    if (!f.fix && !f.fallback) return "";
    return `<details class="ffold" data-ffold="${esc(fold)}"${(chosen.has(fold) ? chosen.get(fold) : isCall(pr, f)) ? " open" : ""}><summary>${
      foldWords(f)}</summary>${f.fix ? foldUi.box("pre", "", esc(f.fix), fold) : ""}${f.fallback
      ? `<div class="ffallback">fallback, which leaves open ${esc(f.stays || "")}: <code>${esc(f.fallback)}</code></div>` : ""}</details>`;
  }

  const markBox = (pr, f) => dropdown.box(dropdown.pairs(marks(pr, f)), f.mark || "",   // its status, in the row's end
    `data-mark="${esc(keyOf(pr))}" data-id="${esc(f.id)}" aria-label="Mark this finding"`, "mark");
  const copyButton = (pr, f) => `<button class="linkbtn" data-copy="${esc(keyOf(pr))}" data-copy-id="${
    esc(f.id)}" title="The finding as text, to paste into a session open in this repo">Copy as prompt${ICON.robot}</button>`;
  const sideId = (pr, f) => `fside-${pr.repo}-${pr.number}-${f.id}`;

  function finding(pr, f) {                             // what is wrong, its owner, its replies, its row, its fix
    const key = keyOf(pr), call = isCall(pr, f);
    return `<div class="finding${f.mark ? " marked" : ""}" id="finding-${esc(pr.repo)}-${pr.number}-${esc(f.id)}">
      <div class="ftext"><span class="fproblem">${esc(f.problem)}</span>${settleLine(pr, f)}</div>${ownerUi.html(pr, f.id)}${threadUi.thread(pr.thread, f.id, when, key)}
      ${side(place(pr, f), call ? "" : threadUi.sendButton(pr, f, LOCAL_PAGE), markBox(pr, f), copyButton(pr, f),
        sideId(pr, f))}${fix(pr, f, `${key} ${pr.review.head} ${f.id}`)}</div>`;
  }

  const FIXED = ["fixed", "done", "fixed locally"];     // a mark that says the finding is dealt with: its settle line is green
  function settled(pr, f) {                             // a settled finding opened: what it found, how it was settled, where, its replies
    const key = keyOf(pr), said = ((pr.thread || {}).threads || {})[f.id] || [], fold = `replies ${key} ${f.id}`;
    const how = (settleOf(pr, f) || {}).text || f.why || `Marked ${f.mark}`;
    return `<div class="finding fsettled marked${FIXED.includes(f.mark) ? " fixed" : ""}" id="finding-${esc(pr.repo)}-${pr.number}-${esc(f.id)}">`
      + `<div class="flab">What it found</div><div class="fproblem">${esc(f.problem)}</div>`
      + `<div class="flab">How it was settled</div><div class="fhow">${esc(how)}</div>`
      + `<div class="flab">Where</div><div class="fwhere">${place(pr, f)}</div>`
      + (said.length ? `<details class="ffold" data-ffold="${esc(fold)}"${chosen.get(fold) ? " open" : ""}><summary>${said.length} repl${
        said.length === 1 ? "y" : "ies"}</summary>${threadUi.thread(pr.thread, f.id, when, key)}</details>` : "")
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
  }

  return {one: finding, settled, side, ordered, isCall, left, review, bind, word, top, settles, fallbackText};
})();
