// ---------- My PRs: an opened card's parts, each under its name ----------
// The maintainer (2026-10-09, on an opened card): "it is unclear where what starts, a bit of a jumble", then "your
// pick" to C2 + › (specs/mycard-parts-accepted.png; mockups/cardparts, extra.css: .k-g2, .k-gl2); then (2026-10-10)
// "now looks better" to specs/mycard-owners-accepted.png: Checks, Merge and Review one line each. Under the card's
// sentence (ui/minemove/) and where it stands (ui/minestrip/), one part after another, its name in a muted left
// column on its part's first line, split by space, no lines. A part with nothing to say is left out:
//   Waits    who its story waits for outside GitHub, what for, the link, and Clear (ui/waitmark/);
//   Branch   behind its base (ui/rebase/), more than one commit (ui/onecommit/), what a rebase did; a conflict is open;
//   Open N   every open item by owner, the settled ones folded (ui/mineopen/), N the open ones;
//   Checks   one line: "✓ all 10 passed", "✕ 1 failed · 9 of 10 passed" (ui/ci/), the required ones that run (ui/cirunning/);
//   Merge    what Merge waits for, while it is on (ui/mergeline/);
//   Sessions one line per PR Watch session on it: working or idle, what it waits for, its runs (bin/sessionlive.py);
//   Review   why Review now did not start; then one line, the criteria's words and a fold with words, "The review:
//            summary, criteria, what it did": the summary, the criteria, the fixed ones and "✓ Reviewed in 6 min" with
//            the review's facts and What it did (ui/cardsteps/); or the steps while it runs and its facts under them.
// The page's esc, when, pushNext and reviewMineSaid.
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

  // the Review part's last line: "✓ Reviewed in 6 min · 6 steps · at 4f1c2a0 · Opus · questions until 14:41" and
  // What it did (ui/cardsteps/), what starts the next review above it; with no finished pass here (or while one
  // runs), the same facts as one muted line, "review done" among them
  function reviewLine(pr, s) {
    const r = pr.review, {byline, hint} = reviewFacts(pr, s), done = running(pr) ? null : (pr.background || pr.past || {}).reviewed;
    const session = sessionLine.brief(pr, r && pr.current ? short(r.head) : "", !!done);
    const notes = [...session.notes, !tellingUi.note(pr) && hint].filter(Boolean);   // nobody claimed it: how to, under the sentence
    const facts = byline && `<span class="mfacts">${byline.replace(/^reviewed at /, "at ")}</span>`;
    const found = r && pr.current ? stageLine.found((r.findings || []).length) : null;   // the panel's summary
    const reviewed = cardSteps.line(keyOf(pr), done, [facts, ...session.facts].filter(Boolean).join(" · "), notes.join(""), found);
    if (reviewed) return reviewed;
    const all = [byline && `<span class="mfacts">${byline}</span>`, ...session.facts, ...notes].filter(Boolean);
    return all.length ? `<div class="rvline">${all.join(" · ")}</div>` : "";
  }

  const opened = new Set();                             // the review folds you opened: "api#199"
  function fold(pr, s) {                                // one line: the criteria's words, then the review's fold with words
    const r = pr.review || {}, line = reviewLine(pr, s), fixed = !!r.previousHead && (r.fixed || []).length > 0;
    const inner = (pr.review ? findingsUi.review(pr) : "") + line;
    if (!inner) return "";
    const words = [r.summary && "summary", ((r.acs || []).length || r.noCriteria) && "criteria", fixed && "what it fixed",
      line && "what it did"].filter(Boolean), ac = criteriaUi.words(pr);
    return `<details class="mrfold" data-mrfold="${esc(keyOf(pr))}"${opened.has(keyOf(pr)) ? " open" : ""}><summary>${ac ? `<span class="mrac">${ac}</span>` : ""}`
      + `<span class="mrmore">${caretUi.html(false)}The review${words.length ? `: ${words.join(", ")}` : ""}</span></summary>${inner}</details>`;
  }
  function review(pr, s) {                              // why Review now did not start; the steps while it runs, else its fold
    const said = reviewMineSaid[keyOf(pr)], run = running(pr);
    return (said ? `<div class="bgline refused"><span class="meta">${esc(said)}</span></div>` : "")
      + (run ? cardSteps.running(keyOf(pr), pr.background.progress) + reviewLine(pr, s) : fold(pr, s));
  }

  function liveLines(pr) {                             // one muted line per PR Watch session on the PR, its hover the detail
    return (pr.live || []).map(one => `<div class="bgline"><span class="meta" title="${esc(one.title)}">${esc(one.text)}</span></div>`).join("");
  }

  const PARTS = [                                       // [kind, its name, its body (HTML, "" for none)], in the card's order
    ["waits", () => "Waits", pr => waitMark.part(pr)],
    ["branch", () => "Branch", pr => (mineItems.inConflict(pr) ? "" : rebaseUi.line(pr)) + oneCommit.line(pr) + rebaseUi.done(pr)],
    ["open", pr => `Open ${mineItems.open(pr).length}`, pr => mineGroups.html(pr)],
    ["sessions", () => "Sessions", pr => liveLines(pr)],
    ["checks", () => "Checks", pr => ciUi.summary(pr) + ciRunning.lines(pr, when)],
    ["merge", () => "Merge", pr => mergeLine.html(pr.merge)],
    ["review", () => "Review", review],
  ];

  function html(pr, s) {                                // s: the page's mineState(pr)
    const parts = PARTS.map(([kind, name, body]) => [kind, name, body(pr, s)]).filter(([, , body]) => body);
    return parts.length ? `<div class="mparts">${parts.map(([kind, name, body]) => `<div class="mpart" data-part="${kind}">`
      + `<div class="mpname">${esc(name(pr))}</div><div class="mpbody">${body}</div></div>`).join("")}</div>` : "";
  }

  function bind(root) {                                 // a status read draws it again: the review's fold stays as you left it
    root.querySelectorAll("details[data-mrfold]").forEach(d => d.ontoggle = () => d.open ? opened.add(d.dataset.mrfold) : opened.delete(d.dataset.mrfold));
  }

  return {html, bind};
})();
