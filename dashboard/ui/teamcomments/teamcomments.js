// ---------- From reviewers: a teammate's open comment on your PR, on its My PRs card as a finding ----------
// (bin/teamcomments/: the check reads a PR of yours when it moved, one with something open every 10 min.) Each is a
// row of the card's Open part (ui/mineopen/, threads()), opened to one() as a finding is (specs/mycard-owners.md, part
// 3); the gallery shows them as the group "From reviewers" (html()). Per thread: its first comment in full ("lena ·
// 14:05 · …"), "outdated" when GitHub says so, its owner, the newest 3 replies (older folded), then one row: where
// (path:line, the thread on GitHub; a comment in the PR's conversation or a review's own text: "in the
// conversation", "in a review", its comment on GitHub; GitHub cannot resolve one, so Done or Not relevant closes it
// here, and Post replies in the conversation), the status menu, which marks it here only, and Copy as prompt. Your
// reply last: "answered, waits for <login>"; resolved on GitHub: "resolved"; either muted and not counted, its draft
// and Post gone (replied: your reply is on GitHub). So is an approval's note said "not changed" (noted), Post kept.
// A "not changed" reply posted with Post every reply on: "waits for <login> to read your reply" (unread), muted too;
// Merge waits for it (bin/teamcomments/readback.py).
// The card's word counts the open ones with the private review's ("2 findings"); a change request outranks it: amber
// "Changes requested by <login>" until that reviewer approves or dismisses. Your session's word on a comment
// (bin/teamcomments/said.py, `pr-watch-ctl.sh comment`) shows under it as a finding's settle line: "fixed, staged"
// (green; "fixed, pushed 4a1b2c3 · replied" once Auto-push's push carried it and its reply is up), "your call" (amber:
// the card needs your call), "not changed", each with why; the reply it drafted shows under that with Post (for a fix,
// once it is pushed) until a reply of yours is on GitHub; Post posts it there in your name, once (Auto-push on: your
// session posts a fix's). Your session's ack: an owner line under it, "API-12 is on it" (ui/owner/, by label). The
// page's esc, api, toast, threadUi, findingsUi and ownerUi; Copy as prompt is the page's (data-copy); threadUi.bind()
// opens the older replies' folds as a finding's; when, the prompt's icon and a view are props.
const teamUi = (() => {
  const MARKS = [["", "Open"], ["done", "Done"], ["not relevant", "Not relevant"], ["left as is", "Left as is"]];
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const threads = pr => (pr.fromReviewers || {}).threads || [];
  const wordOf = t => t.mark || (t.resolved ? "resolved" : t.noted ? "not changed" : t.answered ? "answered" : "");   // "": open
  const open = pr => threads(pr).filter(t => !wordOf(t));
  const ON_NO_LINE = {conversation: "in the conversation", review: "in a review"};   // by its kind: conversation.py
  const placeOf = t => ON_NO_LINE[t.kind] || `${t.path || "the PR"}${t.line ? ":" + t.line : ""}`;
  const waitsFor = t => ([...t.comments].reverse().find(c => !c.mine) || {by: t.by}).by;   // the one you answered
  const SAID = {"fixed": "fixed", "your call": "call", "not changed": "unchanged"};   // a word's kind: findings.css's fs-*
  const staged = (pr, w) => w.state === "fixed" && !w.pushed && !(w.head && pr.head && w.head !== pr.head);   // not on GitHub yet
  function saidWords(pr, w) {                           // your session's word: "fixed, staged · <why>"
    const what = w.state !== "fixed" ? w.state : w.pushed ? `fixed, pushed ${w.pushed.slice(0, 7)}${w.posted && !w.unsure ? " · replied" : ""}`
      : staged(pr, w) ? "fixed, staged" : "fixed";      // a push of yours since: no longer staged
    return `<span class="fsettle fs-${SAID[w.state] || "unchanged"}">${esc(what)}${w.why ? ` · ${esc(w.why)}` : ""}</span>`;
  }
  function draft(pr, t, when) {                         // the reply your session drafted: Post once its fix is pushed,
    const w = t.said || {};                             // until a reply of yours is on GitHub or the thread is resolved
    if (!w.reply || t.replied || t.resolved) return "";
    const head = w.posted ? `<span class="tdhead">your reply, posted ${esc(when(w.posted))}</span>`
      : staged(pr, w) ? `<span class="tdhead">reply to post once the fix is pushed</span>`
      : `<span class="tdhead">reply to post</span><button class="linkbtn" data-teampost="${esc(keyOf(pr))}" data-thread="${esc(t.id)}" title="Posts this reply on GitHub in your name, ${t.kind ? "in the PR's conversation" : "in this comment's thread"}">Post</button>`;
    return `<div class="tdraft">${head}<div class="tdtext">${esc(w.reply)}</div></div>`;
  }

  function over(pr, s) {                                // s: the card's state by its review; with its teammates' say
    const asks = (pr.fromReviewers || {}).changesRequested || [], left = open(pr);
    if (s.kind === "reviewing" || s.kind === "queued" || !asks.length && !left.length) return s;
    const amber = {kind: "findings", colour: "amber", rank: 0, needs: true};
    if (asks.length) return Object.assign({}, s, amber, {word: `Changes requested by ${esc(asks.join(", "))}`});
    const mine = s.kind === "findings" && pr.current ? ((pr.review || {}).findings || []).filter(f => !f.mark) : [];
    return Object.assign({}, s, amber, {word: s.kind !== "findings" || s.word === findingsUi.word(mine)
      ? findingsUi.word([...mine, ...left]) : `${s.word} · ${left.length} from reviewers`});   // a debate's word stays
  }

  // a thread's comments as a finding's replies (threadUi): its first is the item's full text, then the newest 3
  const shownOf = t => ({threads: {[t.id]: t.comments.map(c => ({who: c.by, at: c.at, parts: [{kind: "text", text: c.text}]}))}});
  function state(pr, t) {                               // "outdated", "answered, waits for <login>", your session's word
    const words = `${t.outdated ? '<span class="tout">outdated</span>' : ""}${t.resolved ? '<span class="tanswered">resolved</span>'
      : t.unread ? `<span class="tanswered">waits for ${esc(t.unread)} to read your reply</span>`
      : t.answered && !t.noted ? `<span class="tanswered">answered, waits for ${esc(waitsFor(t))}</span>` : ""}${t.said ? saidWords(pr, t.said) : ""}`;
    return words ? `<div class="ftext">${words}</div>` : "";
  }
  function one(pr, t, when, icon = "", view) {         // a comment: in full, its state, owner, replies, row, draft
    const key = keyOf(pr), shown = shownOf(t);
    return `<div class="finding${t.mark || t.answered ? " marked" : ""}" id="team-${esc(pr.repo)}-${pr.number}-${esc(t.id)}">
      ${threadUi.first(shown, t.id, when, key)}${state(pr, t)}${ownerUi.html(pr, t.label, view)}${threadUi.thread(shown, t.id, when, key, 1)}
      ${findingsUi.side(`<a class="fline" href="${esc(t.url)}" target="_blank" rel="noopener" title="${t.kind ? "This comment on GitHub"
        : "This thread on GitHub"}">${esc(placeOf(t))}</a>`, "", dropdown.box(dropdown.pairs(MARKS), t.mark || "", `data-teammark="${esc(key)}" data-thread="${
        esc(t.id)}" aria-label="Mark this comment, here only: nothing changes on GitHub"`, "mark"), `<button class="linkbtn" data-copy="${esc(key)}" data-copy-id="${
        esc(t.id)}" title="The comment as text, with its place and link, to paste into a session open in this repo">Copy as prompt${icon}</button>`)}${draft(pr, t, when)}</div>`;
  }
  function html(pr, when, icon = "", view) {            // the group "From reviewers": every comment, for the gallery
    return threads(pr).length ? `<div class="findings fromreviewers"><div class="ffile">From reviewers</div>${
      threads(pr).map(t => one(pr, t, when, icon, view)).join("")}</div>` : "";
  }

  function prompted(pr) {                               // each thread as the page's Copy as prompt takes a finding (promptOf)
    return threads(pr).map(t => ({id: t.id, file: t.path || "", line: t.line, mark: wordOf(t),
      problem: `A teammate's comment${t.kind ? " " + placeOf(t) : ""}, from ${t.by} on GitHub (${t.url})${t.outdated ? ", on an outdated line" : ""}:\n`
        + t.comments.map(c => `${c.by}: ${c.text}`).join("\n")}));
  }
  function bind(root) {                                 // the status menu: here only, kept by the server; Post
    root.querySelectorAll("button[data-teammark]").forEach(box => box.onchange = async () => {
      const [repo, pr] = box.dataset.teammark.split("#");
      box.closest(".finding").classList.toggle("marked", !!box.value);
      const said = await api.post("/api/teamcomments/mark", {repo, pr: Number(pr), id: box.dataset.thread, mark: box.value})
        .catch(() => ({ok: false, message: "Not marked: the dashboard did not answer"}));
      if (!said.ok) toast(said.message || "Not marked", true);
    });
    root.querySelectorAll("button[data-teampost]").forEach(button => button.onclick = async () => {
      const [repo, pr] = button.dataset.teampost.split("#");
      button.disabled = true;                           // one click, one post: the server takes the draft once too
      const said = await api.post("/api/teamcomments/post", {repo, pr: Number(pr), id: button.dataset.thread})
        .catch(() => ({ok: false, message: "Not posted: the dashboard did not answer"}));
      toast(said.message || (said.ok ? "Posted" : "Not posted"), !said.ok);
      if (!said.ok) button.disabled = false;
    });
  }

  const at = (h, m) => `2026-10-07T${h}:${m}:00Z`;
  const said = (id, by, text, h = "14", mine = false) => ({id, by, text, at: at(h, "05"), url: `https://github.com/acme/api/pull/12#discussion_r${id}`, mine});
  const thread = (more = {}) => Object.assign({id: "PRRT_1", label: "c1", path: "src/orders/OrderService.java", line: 42, outdated: false,
    url: "https://github.com/acme/api/pull/12#discussion_r1", by: "lena", answered: false, mark: null,
    comments: [said(1, "lena", "This runs outside the transaction: a failed save leaves the order half written.")]}, more);
  const pr = (list, owners) => ({repo: "api", number: 12, fromReviewers: {threads: list, changesRequested: []}, thread: {owners}});
  const view = {when: stamp => stamp.slice(11, 16), seconds: () => 180, span: () => "3 min", local: false};
  function draw(el, {list, owners}) { el.innerHTML = `<div class="band mine"><div class="card minecard open">${html(pr(list, owners), view.when, "", view)}</div></div>`; }
  return Object.assign(part("teamcomments", {draw, frame: "fromreviewers-frame", states: {
    "one open comment": {list: [thread()]},
    "told to your session, on it": {list: [thread()], owners: {c1: {kind: "on it", who: "API-12", since: at("15", "10")}}},
    "answered by you, outdated": {list: [thread({outdated: true, answered: true, replied: true, comments: [thread().comments[0], said(2, "me", "Moved it inside, see 4a1b2c3.", "15", true)]})]},
    "resolved on GitHub": {list: [thread({answered: true, resolved: true, said: {state: "fixed", why: "the save runs in the transaction now",
      reply: "Good catch: the save is inside the transaction now.", at: at("15", "10"), pushed: "4a1b2c3d"}})]},
    "in the conversation, long, folded": {list: [thread({id: "IC_7", label: "c7", kind: "conversation", path: null, line: null,
      url: "https://github.com/acme/api/pull/12#issuecomment-7", comments: [said(7, "lena", ["1. OrderError builds its message by joining strings: use String.format.",
        "   Where: OrderError.java:18.", "2. Limits has a public constructor: make it private and add of().", "   Where: Limits.java:9.",
        "3. The reason codes are bare strings: make them an enum.", "   Where: Reasons.java:4.", "Fix all three before the merge."].join("\n"))]})]},
    "a long thread, older folded": {list: [thread({path: "README.md", line: null, comments: [1, 2, 3, 4, 5].map(n => said(n, n % 2 ? "lena" : "sam", `Comment ${n} of the thread.`, String(10 + n)))})]},
    "marked done": {list: [thread({mark: "done"})]},
    "fixed, staged, its reply waits for the push": {list: [thread({said: {state: "fixed", why: "the save runs in the transaction now",
      reply: "Good catch: the save is inside the transaction now.", at: at("15", "10")}})]},
    "fixed, pushed, a reply to post": {list: [thread({said: {state: "fixed", why: "the save runs in the transaction now",
      reply: "Good catch: the save is inside the transaction now.", at: at("15", "10"), pushed: "4a1b2c3d"}})]},
    "your call": {list: [thread({said: {state: "your call", why: "it asks for a new table: the ticket does not say", reply: "", at: at("15", "10")}})]},
    "not changed, reply posted": {list: [thread({answered: true, said: {state: "not changed", why: "the retry already wraps it",
      reply: "The retry wraps this call already, so it stays.", at: at("15", "10"), posted: at("15", "20")}})]},
    "not changed, posted by itself, waits to be read": {list: [thread({answered: true, replied: true, unread: "lena",
      comments: [thread().comments[0], said(2, "me", "The retry wraps this call already, so it stays.", "15", true)],
      said: {state: "not changed", why: "the retry already wraps it",
        reply: "The retry wraps this call already, so it stays.", at: at("15", "10"), posted: at("15", "20"), waits: true}})]},
  }}), {threads, open, wordOf, over, one, prompted, bind});
})();
