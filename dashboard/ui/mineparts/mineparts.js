// ---------- My PRs: an opened card's parts, each under its name ----------
// The maintainer (2026-10-09): "it is unclear where what starts, a bit of a jumble", then "your pick" to C2 + ›
// (specs/mycard-parts-accepted.png; mockups/cardparts); 2026-10-10: "now looks better" (specs/mycard-owners-accepted.png).
// One part after another under the step bar; a part with nothing to say is left out:
//   Open     every open item by owner (ui/mineopen/), over the whole card, under no name;
//   Waits    who its story waits for outside GitHub, what for, the link, and Clear (ui/waitmark/);
//   Branch   behind its base (ui/rebase/), more than one commit (ui/onecommit/), what a rebase did;
//   Sessions one line per PR Watch session on it: working or idle, what it waits for, its runs (bin/sessionlive.py);
//   Merge    why Merge does not go: held, refused, blocked or on another base (ui/mergeline/).
// Each but Open has its name as a small muted heading. reviewRow() is the Review row under them (card-redesign.md,
// round 10): "Review", the criteria's count that opens the review (summary, criteria, what it fixed, the facts,
// "Settled · N"), What it did › (ui/cardsteps/) at the right; the steps while it runs. The page's esc, pushNext and
// reviewMineSaid.
const mineParts = (() => {
  const short = h => esc(String(h || "").slice(0, 7));
  const running = mineItems.running;
  const keyOf = pr => `${pr.repo}#${pr.number}`;

  function reviewFacts(pr, s) {                         // {byline, hint}: the review's facts (HTML), what starts the next one
    const r = pr.review, b = pr.background;
    let byline = "", hint = "";
    if (running(pr) && b.asking) byline += " · may be waiting for your answer";
    if (r && pr.current) {
      const all = r.findings || [], left = all.filter(f => !f.mark).length, local = all.filter(f => f.mark === "fixed locally").length;
      byline += ` · reviewed at ${short(r.head)}` + (!all.length ? ": nothing found" : s.kind === "findings" && left === all.length ? ""
        : `: ${all.length} finding${all.length === 1 ? "" : "s"}${left !== all.length ? `, ${left} open` : ""}${local ? `, ${local} fixed locally` : ""}`) + (r.noTicket ? " · no ticket" : "");
      if (r.previousHead) {
        const fresh = all.filter(f => f.since === "new").length, fixed = (r.fixed || []).length;
        byline += ` · ${r.recheck ? "recheck " : ""}since ${short(r.previousHead)}: ${fixed} fixed, ${fresh} new`;
      }
      if (r.carried) byline += r.carried.local ? " · reviewed before the push" : ` · carried over from ${short(r.carried.from)} after a rebase on ${esc(r.carried.base || "main")} ${short(r.carried.main)}`;
      const onGitHub = all.filter(f => !f.mark).every(f => f.where);   // only the PR's description or title: an edit there, no push
      if (left || local) hint = `<span class="pushhint">${left ? pushNext(pr, onGitHub ? "an edit of the PR" : "a push") : "A push of what the review read locally needs no new review."}</span>`;
    } else if (r) byline += (pr.changedSince ? ` · ${esc(pr.changedSince)} since the review of ${short(r.head)}`
      : pr.edited ? ` · title or description edited since the review of ${short(r.head)}` : ` · pushed since the review of ${short(r.head)}`)
      + (s.kind === "unreviewed" ? `: <b>Review now</b> reviews ${pr.edited || pr.changedSince ? "it again" : short(pr.head)}` : "");
    return {byline: byline.replace(/^ · /, ""), hint};
  }

  // the Review's facts line: "✓ Reviewed in 6 min · 6 steps · at 4f1c2a0 · Opus · questions until 14:41" (What it did
  // too, unless link is false), what starts the next review above it; with no finished pass here, one muted line
  const doneOf = pr => running(pr) ? null : (pr.background || pr.past || {}).reviewed;   // the finished pass here
  const foundOf = pr => pr.review && pr.current ? stageLine.found((pr.review.findings || []).length) : null;   // the panel's summary
  function reviewLine(pr, s, link = true) {
    const r = pr.review, {byline, hint} = reviewFacts(pr, s), done = doneOf(pr);
    const session = sessionLine.brief(pr, r && pr.current ? short(r.head) : "", !!done);
    const notes = [...session.notes, !tellingUi.note(pr) && hint].filter(Boolean);   // nobody claimed it: how to, under the sentence
    const facts = byline && `<span class="mfacts">${byline.replace(/^reviewed at /, "at ")}</span>`;
    const reviewed = cardSteps.line(keyOf(pr), done, [facts, ...session.facts].filter(Boolean).join(" · "), notes.join(""), foundOf(pr), link);
    if (reviewed) return reviewed;
    const all = [byline && `<span class="mfacts">${byline}</span>`, ...session.facts, ...notes].filter(Boolean);
    return all.length ? `<div class="rvline">${all.join(" · ")}</div>` : "";
  }

  const opened = new Set();                             // the reviews you opened: "api#199"
  // The Review row: "Review", the criteria's count as the button that opens the review (the summary, the criteria, what
  // it fixed, the review's facts, Settled), What it did › at the right; the steps while it runs; why Review now did not
  // start above it
  function reviewRow(pr, s) {
    const key = keyOf(pr), said = reviewMineSaid[key], head = more => `<div class="mrrow"><span class="mrhead">Review</span>${more}</div>`;
    const refused = said ? `<div class="bgline refused"><span class="meta">${esc(said)}</span></div>` : "";
    if (running(pr)) return `${refused}<div class="mreview">${head("")}${cardSteps.running(key, pr.background.progress)}${reviewLine(pr, s)}</div>`;
    const inner = (pr.review ? findingsUi.review(pr) : "") + reviewLine(pr, s, false) + mineGroups.settled(pr), open = opened.has(key);
    return !inner ? refused : `${refused}<div class="mreview">${head(`<button class="mrtoggle" data-mrfold="${esc(key)}" aria-expanded="${open}">`
      + `<span class="mrac">${esc(criteriaUi.count(pr) || "Summary")}</span>${caretUi.html(open)}</button>${cardSteps.didLink(key, doneOf(pr), foundOf(pr))}`)}`
      + `<div class="mrbody"${open ? "" : " hidden"}>${inner}</div></div>`;
  }

  function liveLines(pr) {                             // one muted line per PR Watch session on the PR, its hover the detail
    return (pr.live || []).map(one => `<div class="bgline"><span class="meta" title="${esc(one.title)}">${esc(one.text)}</span></div>`).join("");
  }

  const BLOCKS = ["held", "refused", "blocked", "base"];   // the merge lines that say why it does not go: the Merge step cuts them to one word
  const PARTS = [                                       // [kind, its name (null: the part spans the card, under no name), its body (HTML, "" for none)], in the card's order
    ["open", null, pr => mineGroups.open(pr)],
    ["waits", () => "Waits", pr => waitMark.part(pr)],
    ["branch", () => "Branch", pr => (mineItems.inConflict(pr) ? "" : rebaseUi.line(pr)) + oneCommit.line(pr) + rebaseUi.done(pr)],
    ["sessions", () => "Sessions", pr => liveLines(pr)],
    ["merge", () => "Merge", pr => BLOCKS.includes((pr.merge || {}).kind) ? mergeLine.html(pr.merge) : ""],
  ];

  const part = (name, body, kind = "") => `<div class="mpart"${kind && ` data-part="${kind}"`}><div class="mpname">${name}</div><div class="mpbody">${body}</div></div>`;   // a named part
  function html(pr, s) {                                // s: the page's mineState(pr)
    const parts = PARTS.map(([kind, name, body]) => [kind, name, body(pr, s)]).filter(([, , body]) => body);
    return parts.length ? `<div class="mparts">${parts.map(([kind, name, body]) => name
      ? part(esc(name(pr)), body, kind)
      : `<div class="mpart wide" data-part="${kind}"><div class="mpbody">${body}</div></div>`).join("")}</div>` : "";
  }

  function bind(root) {                                 // a status read draws it again: the review stays as you left it
    root.querySelectorAll("button[data-mrfold]").forEach(button => button.onclick = () => {
      const body = button.closest(".mreview").querySelector(".mrbody"), open = body.hidden, key = button.dataset.mrfold;
      body.hidden = !open; button.setAttribute("aria-expanded", String(open)); button.querySelector(".fcaret").classList.toggle("on", open);
      if (open) { opened.add(key); foldUi.bind(body); } else opened.delete(key);
    });
  }

  return {html, reviewRow, part, bind};
})();
