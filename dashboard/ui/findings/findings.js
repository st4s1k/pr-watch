// ---------- My PRs: a private review's findings on its card, critical first ----------
// An opened card's Open part (ui/mineparts/; mockups/cardparts, the maintainer 2026-10-09: "your pick" to C2 + ›):
// each finding as its severity and where on its first line (a file and line, or the PR's description), what is wrong
// under it, its owner under that (ui/owner/: who is on it and since when), then a blue › with words saying what it
// opens to ("The finding, its fix and 2 replies"): the fix, Send to my session, its mark and Copy as prompt, where its
// debate stands (pr.settle), its thread (threadUi). Each stays as you left it; one that waits for your call starts
// open: its box is the control that settles it. The Review part takes the review's summary, the ticket's criteria
// (criteriaUi) and what the head fixed, per file; a long fix folds (foldUi). The page's esc, when, ICON, threadUi,
// LOCAL_PAGE and fixedShown.
const findingsUi = (() => {
  const placeOf = f => f.where ? `@${f.where}` : f.file || "";   // a finding about the PR's description or title: under it, not a file
  const critical = f => f.severity === "critical";
  const ordered = all => [...all.filter(critical), ...all.filter(f => !critical(f))];   // critical first, else as found
  const word = open => {                                // the card's word for the open ones: "2 findings · 1 critical"
    const n = open.filter(critical).length;
    return `${open.length} finding${open.length === 1 ? "" : "s"}${n ? ` · ${n} critical` : ""}`;
  };
  const settleOf = (pr, f) => ((pr.settle || {}).findings || {})[f.id];   // bin/settle/words.py line()
  function settleLine(pr, f) {                          // its state; "your call": both positions, one line each
    const s = settleOf(pr, f);
    if (!s) return f.why ? `<span class="fwhy">${esc(f.why)}</span>` : "";
    return `<span class="fsettle fs-${esc(s.kind)}">${esc(s.text)}</span>${s.kind === "call" ? `<span class="fpos">review: ${
      esc(s.review)}</span><span class="fpos">${esc(threadUi.sessionName(pr))}: ${esc(s.session)}</span>` : ""}`;
  }
  const marks = (pr, f) => {                            // the box: a finding gone to you also takes either side's fix
    const call = (settleOf(pr, f) || {}).kind === "call";
    return [["", call ? "Your call" : "Open"], ...call ? [["pick:review", "The review's fix"], ["pick:session",
      `${esc(threadUi.sessionName(pr))}'s fix`]] : [], ["done", "Done"], ...f.mark === "fixed locally" ? [["fixed locally",
      "Fixed locally"]] : [], ["not relevant", "Not relevant"], ["left as is", "Left as is"]];
  };
  const top = (pr, left) => (pr.settle || {}).top || (left.length ? word(left) : "all agreed · ready to push");   // the card's first line
  const settles = value => !!value && !value.startsWith("pick:");   // a mark; a pick of a fix keeps the finding open
  const fallbackText = f => f.fallback ? `\n\nFallback, which leaves open ${f.stays || ""}:\n${f.fallback.trimEnd()}` : "";   // Copy as prompt's

  const chosen = new Map();                             // "api#199 <head> f1" → open: your click, kept through a redraw
  const replies = (pr, f) => (((pr.thread || {}).threads || {})[f.id] || []).length;
  function foldWords(pr, f) {                           // what the fold opens to: "The finding, its fix and 2 replies"
    const n = replies(pr, f), parts = ["The finding", f.fix && (f.where ? "the suggested words" : "its fix"),
      n && `${n} repl${n === 1 ? "y" : "ies"}`].filter(Boolean);
    return parts.length < 2 ? parts[0] : `${parts.slice(0, -1).join(", ")} and ${parts.at(-1)}`;
  }
  function place(pr, f) {                               // where, after its severity: "retry.py :48", "description"
    if (f.where || !f.file) return `<a class="fline" href="${esc(pr.url)}" target="_blank" rel="noopener" title="The PR on GitHub">${esc(f.where || "the PR")}</a>`;
    const name = f.file.slice(f.file.lastIndexOf("/") + 1), at = f.line ? ` :${f.line}` : "";
    return `<a class="fline" href="${esc(f.link || pr.url)}" target="_blank" rel="noopener" title="${esc(f.file)}${f.line
      ? `, line ${f.line}, on GitHub at the head reviewed` : ""}">${esc(name)}${at}</a>`;
  }

  function finding(pr, f) {                             // its severity and where, what is wrong, its owner, its fold
    const r = pr.review, key = `${pr.repo}#${pr.number}`, fold = `${key} ${r.head} ${f.id}`, call = (settleOf(pr, f) || {}).kind === "call";
    const sev = f.severity ? `<span class="fsev s-${esc(f.severity)}">${esc(f.severity)}</span><span class="fdot"> · </span>` : "";
    return `<div class="finding${f.mark ? " marked" : ""}" id="finding-${esc(pr.repo)}-${pr.number}-${esc(f.id)}">
      <div class="fwhere">${sev}${place(pr, f)}</div><div class="ftext">${r.previousHead && f.since === "new" ? '<span class="fnew">new</span>' : ""}<span class="fproblem">${
        esc(f.problem)}</span>${settleLine(pr, f)}</div>${ownerUi.html(pr, f.id)}
      <details class="ffold" data-ffold="${esc(fold)}"${(chosen.has(fold) ? chosen.get(fold) : call) ? " open" : ""}><summary>${esc(foldWords(pr, f))}</summary>${f.fix
        ? foldUi.box("pre", "", esc(f.fix), fold) : ""}${f.fallback
        ? `<div class="ffallback">fallback, which leaves open ${esc(f.stays || "")}: <code>${esc(f.fallback)}</code></div>` : ""}
        <div class="fside" id="fside-${esc(pr.repo)}-${pr.number}-${esc(f.id)}">${call ? "" : threadUi.sendButton(pr, f, LOCAL_PAGE)}
          <select data-mark="${esc(key)}" data-id="${esc(f.id)}" aria-label="Mark this finding">${marks(pr, f)
            .map(([v, t]) => `<option value="${v}"${(f.mark || "") === v ? " selected" : ""}>${t}</option>`).join("")}</select><button class="linkbtn" data-copy="${esc(key)}" data-copy-id="${esc(f.id)}" title="The finding as text, to paste into a session open in this repo">Copy as prompt${ICON.robot}</button></div>${threadUi.thread(pr.thread, f.id, when, key)}</details></div>`;
  }

  const left = pr => (pr.review.findings || []).filter(f => !f.mark).length;   // the open ones: the Open part's name counts them

  function open(pr) {                                   // the Open part: each finding, critical first; "" for none
    const all = ordered(pr.review.findings || []);
    return all.length ? `<div class="findings">${all.map(f => finding(pr, f)).join("")}</div>` : "";
  }

  function fixedList(pr) {                              // what the head fixed, per file, muted, a check before each
    const r = pr.review, key = `${pr.repo}#${pr.number}`, fixed = r.previousHead ? r.fixed || [] : [];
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

  function review(pr) {                                 // the Review part's top: the summary, the criteria, the fixed ones
    const r = pr.review, inner = (r.summary ? `<div class="fhead">${esc(r.summary)}</div>` : "") + criteriaUi.html(pr) + fixedList(pr);
    return inner ? `<div class="freview">${inner}</div>` : "";   // Copy all: in the card's bar
  }

  function bind(root) {                                 // after the cards are drawn: a fold stays as you left it; opened,
    root.querySelectorAll("details[data-ffold]").forEach(d => d.ontoggle = () => {   // its long fix is measured and cut
      chosen.set(d.dataset.ffold, d.open);
      if (d.open) foldUi.bind(d);
    });
  }

  return {open, left, review, bind, word, top, settles, fallbackText};
})();
