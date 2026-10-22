// ---------- an opened card's review line, in the bands of others' PRs ----------
// One 12.5 px line says how the last review ended: "Approved · eae8a23 · yesterday 11:17 · 3 min, 4 steps, 26 actions",
// the result word in its tone, "comments only" (its why on hover) when the PR's level is Comments only, then the head
// the review read, when it ended, and its numbers. No review yet: "Not reviewed yet · comments only", or no line. Its
// "What it did ›" goes in the card's one row of links. Reviewing now, Queued, Author's turn and Not reviewed
// (mockups/review-band/b.png, the maintainer 2026-10-22: "b"); Your turn, Ready, Quiet and My PRs keep their own lines.
// The page's esc, when, LEVEL_TEXT, stageLine (ui/stageline/) and cardSteps (ui/cardsteps/).
const reviewLine = (() => {
  const TURNS = ["reviewing", "author", "skipped", "queued"];
  const on = pr => TURNS.includes(pr.turn);

  // the level's why, on hover: its pill's (Not reviewed's) and the review line's "comments only"
  const levelTip = pr => `${pr.levelWhy} → ${LEVEL_TEXT[pr.level]}`
    + (pr.level === "comments" ? ": the review holds the merge while it runs (its lock), then leaves only comments: never an approval or a change request" : "")
    + " (⚙ Settings → Rules)";

  const upper = words => words.charAt(0).toUpperCase() + words.slice(1);

  // {line, did}: the line's HTML ("" with nothing to say) and the What it did › link for the row of links
  function html(pr, key) {
    const bg = pr.background || {}, past = pr.past || {}, done = (pr.background || pr.past || {}).reviewed, res = stageLine.result(pr);
    const only = pr.level === "comments" ? `<span title="${esc(levelTip(pr))}">comments only</span>` : "";
    const line = parts => parts.some(Boolean) ? `<div class="revline">${parts.filter(Boolean).join(" · ")}</div>` : "";
    if (!res) return {line: line([only && "Not reviewed yet", only]), did: ""};
    const head = String((done || {}).head || past.head || pr.head || "").slice(0, 7), at = (done || {}).endedAt || bg.passEndedAt || past.at;
    return {line: line([`<span class="result ${res.tone}">${esc(upper(res.words))}</span>`, only, esc(head), at && esc(when(at)), esc(cardSteps.brief(done))]),
      did: cardSteps.didLink(key, done, res)};
  }

  return {on, html, levelTip};
})();
