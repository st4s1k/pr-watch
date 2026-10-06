// ---------- Talk: what your session and the review said about a finding, under it on its My PRs card ----------
// One plain line per message, "<who> · <time> · <text>", newest last; past 3 the older ones fold. A finding whose
// last word is your session's question says "waiting for the review's answer since 22:27", and why once it is late
// (dashboard/talkcard.py). Send to my session on a finding and Send all to my session at the card's foot tell the
// Claude session on the PR's branch (dashboard/minetalk.py); one told by itself that waits for its answer shows when
// it went instead. The page's esc, when and act; the gallery gives its own time.
const talkUi = (() => {
  const SHOWN = 3;                                      // the newest lines shown; the older ones fold
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  function thread(talk, id, at) {                       // talk: the card's (pr.talk), id: the finding's, at: a time in words
    const said = ((talk || {}).threads || {})[id] || [], wait = ((talk || {}).waiting || {})[id];
    if (!said.length && !wait) return "";
    const line = m => `<div class="tline">${esc(m.who)} · ${esc(at(m.at))} · ${esc(m.text)}</div>`;
    const older = said.slice(0, -SHOWN), newest = said.slice(-SHOWN);
    return `<div class="talk">${older.length ? `<details class="tmore"><summary>${older.length} earlier</summary>${older.map(line).join("")}</details>` : ""}${
      newest.map(line).join("")}${wait ? `<div class="twait">waiting for the review's answer since ${esc(at(wait.since))}${wait.why ? ` · ${esc(wait.why)}` : ""}</div>` : ""}</div>`;
  }

  const toldAt = (pr, f) => ((pr.talk || {}).told || {})[f.id];   // told by itself, no answer yet (Auto-fix on)
  const sessionName = pr => ((pr.talk || {}).tell || {}).name || "your session";
  function sendButton(pr, f, local) {                   // muted "sent to API-12 at 20:58" until your session answers it
    if (!local || f.mark) return "";
    const at = toldAt(pr, f);
    return `<button class="linkbtn${at ? " fsent" : ""}" data-talk-send="${esc(keyOf(pr))}" data-id="${esc(f.id)}" title="${at
      ? "Told to your session, no answer yet: a press sends nothing"
      : "Tells the Claude session on this PR's branch this finding; it answers with one pr-watch command, shown here"}">${at
      ? `sent to ${esc(sessionName(pr))} at ${esc(when(at))}` : "Send to my session"}</button>`;
  }
  function sendAllButton(pr, local) {                   // the card's foot: the open findings not told yet
    if (!local || pr.review.findings.every(f => f.mark || toldAt(pr, f))) return "";
    return `<button class="linkbtn" data-talk-send="${esc(keyOf(pr))}" title="The open findings not told yet, to the Claude session on this PR's branch in one message">Send all to my session</button>`;
  }
  function bind(root) {
    root.querySelectorAll("[data-talk-send]").forEach(button => button.onclick = () => {
      const [repo, pr] = button.dataset.talkSend.split("#");
      act("talk-send", button, {repo, pr: Number(pr), ...(button.dataset.id ? {id: button.dataset.id} : {})});
    });
  }

  const draw = (el, {talk, id}) => { el.innerHTML = thread(talk, id, iso => iso.slice(11, 16)); };
  const said = (who, at, text) => ({who, at, text});
  const talk = more => Object.assign({threads: {f1: [said("API-12", "2026-10-06T20:27:00Z", "fixed locally"),
    said("review", "2026-10-06T20:29:00Z", "read it: f1 fixed locally against 6bc7a0c")]}, waiting: {}, told: {}}, more);
  return Object.assign(part("talk", {draw, frame: "panel finding", states: {
    "a short talk": {talk: talk(), id: "f1"},
    "folded past 3": {talk: talk({threads: {f1: ["is this still needed?", "yes: the retry loops forever", "fixed locally",
      "read it: fixed locally", "noted, ready to push"].map((text, i) => said(i % 2 ? "review" : "API-12", `2026-10-06T20:2${i}:00Z`, text))}}), id: "f1"},
    "waiting": {talk: talk({threads: {f1: [said("API-12", "2026-10-06T22:27:00Z", "why is this a problem?")]},
      waiting: {f1: {since: "2026-10-06T22:27:00Z", why: ""}}}), id: "f1"},
    "waiting, late": {talk: talk({threads: {f1: [said("API-12", "2026-10-06T22:27:00Z", "fixed locally")]},
      waiting: {f1: {since: "2026-10-06T22:27:00Z", why: "the review's session runs but did not answer (busy): Open terminal shows it"}}}), id: "f1"},
  }}), {thread, sendButton, sendAllButton, bind});
})();
