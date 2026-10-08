// ---------- My PRs: a private review's findings on its card, per file, critical first ----------
// Each: its text, its owner under it (ui/owner/: who is on it and since when), its code, then one row: Send to my
// session on the left while nobody has it; its mark and Copy as prompt on the right. Under each where its debate stands (pr.settle: "debating · round 2", "agreed: … · fixed, checked by the review",
// "your call" with both positions, picked in its box), then its thread (threadUi); under them the ticket's criteria
// (criteriaUi), then what the head fixed; a long fix folds (foldUi). The page's esc, when, ICON, threadUi, LOCAL_PAGE
// and fixedShown.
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

  function html(pr) {                                   // per file: what is wrong, the fix, its line on GitHub, your mark
    const r = pr.review, all = ordered(r.findings || []), key = `${pr.repo}#${pr.number}`;
    if (!all.length && !(r.fixed || []).length && !r.summary && !(r.acs || []).length) return "";   // a clean one keeps its summary
    const files = [...new Set(all.map(placeOf))];
    const fileLink = f => f.link ? f.link.replace(/#L\d+$/, "") : pr.url;
    let html = `<div class="findings">${r.summary ? `<div class="fhead">${esc(r.summary)}</div>` : ""}`;   // Copy all: in the card's bar
    const fileHead = (file, item) => {                    // the folder muted before the name, both wrapping anywhere
      if (file.startsWith("@")) return `<div class="ffile"><a href="${esc(pr.url)}" target="_blank" rel="noopener" title="The PR on GitHub">The PR ${esc(file.slice(1))}</a></div>`;
      const cut = file.lastIndexOf("/") + 1;
      return `<div class="ffile">${file ? `<a href="${esc(fileLink(item))}" target="_blank" rel="noopener" title="${esc(file)}">${cut
        ? `<span class="fdir">${esc(file.slice(0, cut))}</span>` : ""}<span class="fname">${esc(file.slice(cut))}</span></a>` : "The PR"}</div>`;
    };
    for (const file of files) {
      const items = all.filter(f => placeOf(f) === file);
      html += fileHead(file, items[0])
        + items.map(f => `<div class="finding${f.mark ? " marked" : ""}" id="finding-${esc(pr.repo)}-${pr.number}-${esc(f.id)}">
          <div class="ftext">${f.line ? `<a class="fline" href="${esc(f.link)}" target="_blank" rel="noopener" title="This line on GitHub, at the head reviewed">L${f.line}</a>` : ""}${critical(f) ? '<span class="fcrit">critical</span>' : ""}${r.previousHead && f.since === "new" ? '<span class="fnew">new</span>' : ""}<span class="fproblem">${esc(f.problem)}</span>${settleLine(pr, f)}</div>${ownerUi.html(pr, f.id)}${f.fix
            ? foldUi.box("pre", "", esc(f.fix), `${key} ${r.head} ${f.id}`) : ""}${f.fallback
            ? `<div class="ffallback">fallback, which leaves open ${esc(f.stays || "")}: <code>${esc(f.fallback)}</code></div>` : ""}
          <div class="fside" id="fside-${esc(pr.repo)}-${pr.number}-${esc(f.id)}">${(settleOf(pr, f) || {}).kind === "call" ? "" : threadUi.sendButton(pr, f, LOCAL_PAGE)}
            <select data-mark="${esc(key)}" data-id="${esc(f.id)}" aria-label="Mark this finding">${marks(pr, f)
              .map(([v, t]) => `<option value="${v}"${(f.mark || "") === v ? " selected" : ""}>${t}</option>`).join("")}</select><button class="linkbtn" data-copy="${esc(key)}" data-copy-id="${esc(f.id)}" title="The finding as text, to paste into a session open in this repo">Copy as prompt${ICON.robot}</button></div>${threadUi.thread(pr.thread, f.id, when, key)}</div>`).join("");
    }
    html += criteriaUi.html(pr);                          // the ticket's criteria, folded under the findings
    const fixed = r.previousHead ? r.fixed || [] : [];
    if (fixed.length) {                                   // the same form, muted, a check before each: done, not new
      html += `<details class="fixedlist" data-fixed="${esc(key)} ${esc(r.head)}"${fixedShown.has(`${key} ${r.head}`) ? " open" : ""}><summary>Fixed since ${esc(String(r.previousHead).slice(0, 7))}: ${fixed.length}</summary>`;
      for (const file of [...new Set(fixed.map(placeOf))]) {
        const items = fixed.filter(f => placeOf(f) === file);
        html += fileHead(file, items[0]) + items.map(f => `<div class="ffix">${ICON.check}${f.line ? f.link
          ? `<a class="fline" href="${esc(f.link)}" target="_blank" rel="noopener" title="This line on GitHub, at the last head that named it">L${f.line}</a>`
          : `<span class="fline">L${f.line}</span>` : ""}<span class="fproblem">${esc(f.problem)}</span></div>`).join("");
      }
      html += "</details>";
    }
    return html + "</div>";
  }

  return {html, word, top, settles, fallbackText};
})();
