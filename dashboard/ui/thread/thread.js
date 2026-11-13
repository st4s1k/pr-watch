// ---------- Thread: the replies on a finding, under it on its My PRs card ----------
// Per reply "<who> · <time> · " and its text as written (bin/thread/replytext.py): its lines, its lists, its code as
// code blocks, a diff as one line "staged diff · 2 files, +6 −0 · Show"; one past 6 lines folds with Show all
// (foldUi). Newest last; past 3 the older ones fold behind words: "2 earlier replies". A finding whose last word is
// your session's question says "waiting for the review's answer since 22:27", and why once late
// (dashboard/threadcard.py). Send to my session on a finding's row, and Send all in the card's bar, tell the Claude
// session on the PR's branch (dashboard/minethread.py); one told by itself and not answered has no Send: its owner
// line (ui/owner/) says when it went. The page's esc, when and act; the gallery gives its own time.
const threadUi = (() => {
  const SHOWN = 3;                                      // the newest lines shown; the older ones fold
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const inline = text => esc(text).replace(/`([^`\n]+)`/g, "<code>$1</code>").replace(/\*\*([^*\n]+)\*\*/g, "<b>$1</b>");
  const PARTS = {                                       // a reply's parts by kind, each as the card draws it
    text: part => `<span class="ttext">${inline(part.text)}</span>`,
    list: part => `<${part.start != null ? `ol start="${part.start}"` : "ul"}>${part.items.map(item => `<li>${inline(item)}</li>`).join("")}</${
      part.start != null ? "ol" : "ul"}>`,
    code: part => `<pre>${esc(part.text)}</pre>`,
    diff: (part, key) => foldUi.hidden(esc(part.line), `<pre>${esc(part.text)}</pre>`, key),
  };
  const saidOf = (shown, id) => ((shown || {}).threads || {})[id] || [];
  const line = (m, n, id, at, place) => foldUi.box("div", "tline", `${esc(m.who)} · ${esc(at(m.at))} · ${(m.parts || [])
    .map((part, p) => (PARTS[part.kind] || (() => ""))(part, `${place} ${id} ${n} ${p}`)).join("")}`, `${place} ${id} ${n}`);
  const replies = n => `${n} earlier repl${n === 1 ? "y" : "ies"}`;   // the older ones' fold, in words
  // shown: the card's (pr.thread), id: the finding's, at: a time in words, place: its card's key, from: the lines
  // shown elsewhere (a teammate's comment: its first is the item's full text, first())
  function thread(shown, id, at, place = "", from = 0) {
    const wait = ((shown || {}).waiting || {})[id], lines = saidOf(shown, id).map((m, n) => line(m, n, id, at, place)).slice(from);
    if (!lines.length && !wait) return "";
    const older = lines.slice(0, -SHOWN), newest = lines.slice(-SHOWN);
    return `<div class="thread">${older.length ? `<details class="tmore"><summary>${replies(older.length)}</summary>${older.join("")}</details>` : ""}${
      newest.join("")}${wait ? `<div class="twait">waiting for the review's answer since ${esc(at(wait.since))}${wait.why ? ` · ${esc(wait.why)}` : ""}</div>` : ""}</div>`;
  }
  const first = (shown, id, at, place = "") => (m => m ? `<div class="thread tfirst">${line(m, 0, id, at, place)}</div>` : "")(saidOf(shown, id)[0]);

  const toldAt = (pr, f) => ((pr.thread || {}).told || {})[f.id];   // told by itself, no answer yet (Auto-fix on)
  const sessionName = pr => ((pr.thread || {}).tell || {}).name || "your session";
  function sendButton(pr, f, local) {                   // gone while told by itself and not answered: its owner line says so
    if (!local || f.mark || toldAt(pr, f)) return "";
    return `<button class="linkbtn" data-thread-send="${esc(keyOf(pr))}" data-id="${esc(f.id)}" title="Tells the PR's ticket's Claude session this finding; it answers with one pr-watch command, shown here">Send to my session</button>`;
  }
  function sendAllButton(pr, local) {                   // the card's bar: the open findings not told yet
    if (!local || pr.review.findings.every(f => f.mark || toldAt(pr, f))) return "";
    return `<button class="linkbtn" data-thread-send="${esc(keyOf(pr))}" title="The open findings not told yet, to the PR's ticket's Claude session in one message">Send all to my session</button>`;
  }
  function bind(root) {
    root.querySelectorAll(".thread .tmore").forEach(earlier => earlier.ontoggle = () => earlier.open && foldUi.bind(earlier));   // its folds, once shown
    root.querySelectorAll("[data-thread-send]").forEach(button => button.onclick = () => {
      const [repo, pr] = button.dataset.threadSend.split("#");
      act("thread-send", button, {repo, pr: Number(pr), ...(button.dataset.id ? {id: button.dataset.id} : {})});
    });
  }

  const draw = (el, {shown, id}) => {                    // folds measured once the gallery shows it
    el.innerHTML = thread(shown, id, iso => iso.slice(11, 16), "gallery"); queueMicrotask(() => foldUi.bind(el));
  };
  const said = (who, at, text, ...more) => ({who, at, parts: [{kind: "text", text}, ...more]});
  const DIFF = "diff --git a/src/retry.py b/src/retry.py\n--- a/src/retry.py\n+++ b/src/retry.py\n@@ -40,3 +40,5 @@\n"
    + " def send(self):\n+    if self.tries >= 3:\n+        return\n     self.tries += 1";
  const sample = more => Object.assign({threads: {f1: [said("API-12", "2026-10-06T20:27:00Z", "fixed locally"),
    said("review", "2026-10-06T20:29:00Z", "read it: f1 fixed locally against 6bc7a0c")]}, waiting: {}, told: {}}, more);
  return Object.assign(part("thread", {kind: "other", note: "The replies on a finding.", draw, frame: "panel finding", states: {
    "a short thread": {shown: sample(), id: "f1"},
    "folded past 3": {shown: sample({threads: {f1: ["is this still needed?", "yes: the retry loops forever", "fixed locally",
      "read it: fixed locally", "noted, ready to push"].map((text, i) => said(i % 2 ? "review" : "API-12", `2026-10-06T20:2${i}:00Z`, text))}}), id: "f1"},
    "waiting": {shown: sample({threads: {f1: [said("API-12", "2026-10-06T22:27:00Z", "why is this a problem?")]},
      waiting: {f1: {since: "2026-10-06T22:27:00Z", why: ""}}}), id: "f1"},
    "waiting, late": {shown: sample({threads: {f1: [said("API-12", "2026-10-06T22:27:00Z", "fixed locally")]},
      waiting: {f1: {since: "2026-10-06T22:27:00Z", why: "the review's session runs but did not answer (busy): Open terminal shows it"}}}), id: "f1"},
    "its code, a list and a diff": {shown: sample({threads: {f1: [said("API-12", "2026-10-06T22:27:00Z", "fixed locally, staged:",
      {kind: "list", items: ["the retry stops after **3** tries", "`test_retry` covers it"], start: null},
      {kind: "code", text: "if self.tries >= 3:\n    return"},
      {kind: "diff", line: "staged diff · 1 file, +2 −0", text: DIFF})]}}), id: "f1"},
    "long, folded": {shown: sample({threads: {f1: [said("API-12", "2026-10-06T22:27:00Z",
      Array.from({length: 10}, (_, i) => `line ${i + 1} of what the session said`).join("\n"))]}}), id: "f1"},
  }}), {thread, first, sendButton, sendAllButton, bind, sessionName});
})();
