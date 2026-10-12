// ---------- My PRs: an opened card's parts, each under its name ----------
// The maintainer (2026-10-09, on an opened card): "it is unclear where what starts, a bit of a jumble", then "your
// pick" to C2 + › (specs/mycard-parts-accepted.png; mockups/cardparts, extra.css: .k-g2, .k-gl2). Under the card's
// sentence (ui/minesay/), one part after another, its name in a muted left column on its part's first line, split by
// space, no lines. A part with nothing to say is left out:
//   Waits    who its story waits for outside GitHub, what for, the link, and Clear (ui/waitmark/);
//   Branch   behind its base or in conflict (ui/rebase/), more than one commit (ui/onecommit/), what a rebase did;
//   Open N   the review's findings (ui/findings/) and the teammates' comments (ui/teamcomments/), N the open ones;
//   Session  who is on it (ui/telling/), what was sent and pushed (ui/autofix/), how a session claims it;
//   Checks   the failing ones (ui/ci/), the required ones that run (ui/cirunning/), else how many passed;
//   Merge    what Merge waits for, while it is on (ui/mergeline/);
//   Review   why Review now did not start, the summary, the criteria, the fixed ones, then one line: "✓ Reviewed in
//            6 min" with the review's facts and What it did (ui/cardsteps/), or the steps while it runs and its facts
//            under them.
// The page's esc, when, ICON, pushNext and reviewMineSaid.
const mineParts = (() => {
  const short = h => esc(String(h || "").slice(0, 7));
  const running = pr => !!pr.background && pr.background.phase === "reviewing";
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const note = html => html ? `<div class="mpnote">${html}</div>` : "";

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
    } else if (r) byline += (pr.edited ? ` · title or description edited since the review of ${short(r.head)}` : ` · pushed since the review of ${short(r.head)}`)
      + (s.kind === "unreviewed" ? `: <b>Review now</b> reviews ${pr.edited ? "it again" : short(pr.head)}` : "");
    return {byline: byline.replace(/^ · /, ""), hint};
  }

  // the Review part's last line: "✓ Reviewed in 6 min · 6 steps · at 4f1c2a0 · Opus · questions until 14:41" and
  // What it did (ui/cardsteps/), what starts the next review above it; with no finished pass here (or while one
  // runs), the same facts as one muted line, "review done" among them
  function reviewLine(pr, s) {
    const r = pr.review, {byline, hint} = reviewFacts(pr, s), done = running(pr) ? null : (pr.background || pr.past || {}).reviewed;
    const session = sessionLine.brief(pr, r && pr.current ? short(r.head) : "", !!done);
    const notes = [...session.notes, !tellingUi.note(pr) && hint].filter(Boolean);   // nobody claimed it: how to, in Session
    const facts = byline && `<span class="mfacts">${byline.replace(/^reviewed at /, "at ")}</span>`;
    const found = r && pr.current ? stageLine.found((r.findings || []).length) : null;   // the panel's summary
    const reviewed = cardSteps.line(keyOf(pr), done, [facts, ...session.facts].filter(Boolean).join(" · "), notes.join(""), found);
    if (reviewed) return reviewed;
    const all = [byline && `<span class="mfacts">${byline}</span>`, ...session.facts, ...notes].filter(Boolean);
    return all.length ? `<div class="rvline">${all.join(" · ")}</div>` : "";
  }

  function review(pr, s) {                              // why Review now did not start, the review's own, its last line
    const said = reviewMineSaid[keyOf(pr)], run = running(pr);
    return (said ? `<div class="bgline refused"><span class="meta">${esc(said)}</span></div>` : "")
      + (pr.review && !run ? findingsUi.review(pr) : "") + (run ? cardSteps.running(keyOf(pr), pr.background.progress) : "") + reviewLine(pr, s);
  }

  const listed = pr => !!pr.review && !running(pr);     // a review's findings show while none runs
  const PARTS = [                                       // [kind, its name, its body (HTML, "" for none)], in the card's order
    ["waits", () => "Waits", pr => waitMark.part(pr)],
    ["branch", () => "Branch", pr => rebaseUi.line(pr) + oneCommit.line(pr) + rebaseUi.done(pr)],
    ["open", pr => `Open ${(listed(pr) ? findingsUi.left(pr) : 0) + teamUi.open(pr).length}`,
      pr => (listed(pr) ? findingsUi.open(pr) : "") + teamUi.html(pr, when, ICON.robot)],
    ["session", () => "Session", pr => tellingUi.slot(pr) + note(autofixUi.sent(pr)) + autofixUi.pushLine(pr) + note(tellingUi.note(pr))],
    ["checks", () => "Checks", pr => ciUi.lines(pr, when, ICON.robot) + ciRunning.lines(pr, when) || ciUi.passed(pr)],
    ["merge", () => "Merge", pr => mergeLine.html(pr.merge)],
    ["review", () => "Review", review],
  ];

  function html(pr, s) {                                // s: the page's mineState(pr)
    const parts = PARTS.map(([kind, name, body]) => [kind, name, body(pr, s)]).filter(([, , body]) => body);
    return parts.length ? `<div class="mparts">${parts.map(([kind, name, body]) => `<div class="mpart" data-part="${kind}">`
      + `<div class="mpname">${esc(name(pr))}</div><div class="mpbody">${body}</div></div>`).join("")}</div>` : "";
  }

  return {html};
})();
