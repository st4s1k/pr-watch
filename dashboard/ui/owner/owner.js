// ---------- Owner: who is on each open item of a My PRs card, and since when ----------
// One line under a finding or a failing check (bin/owners.py): "API-12 is on it · 3 min", "Sent to API-12 at 14:52",
// "Waits for a session"; amber when the session said not mine or waits for your approval at a prompt in its window
// (bin/promptwait.py), red when stuck (no answer in 20 min: bin/answerclock.py). The first item of a kind that asks
// something carries the card's moves: approval: Open terminal (a session PR Watch started); stuck: Open its window
// (a session PR Watch started), and its line ends "switch the session above" (its name in the card's sentence,
// ui/minemove/) while another session runs; not mine: a box of the sessions and "Send these 2 there"; nobody: begin(), under the card ("Start a fix session"
// and a box with "Give #199 to it", only while no session is on it); boxes are ui/dropdown/'s. A red required check also says PR Watch's re-run
// (bin/checksession/checktell.py), then its check session is "on it". candidates() is also the session's name menu (ui/telling/), the one place to switch the
// session; a switch there asks first, then sends the items owned (movable()) to the session picked. An item stuck turns the
// card red, its word "2 findings · stuck 22 min" (over()).
// The maintainer (2026-10-08): "I see yellow and red, and I don't see anybody fixing it". A view gives the times and
// the Mac: {when, seconds, span, local}, the page's own (when, secondsSince, span, LOCAL_PAGE) unless given; the
// page's esc, act and openTerminal. view() is that view, for the card's other parts (ui/minemove/, ui/minestrip/).
// The clock ("on it 3 min") is wrapped by ticking() in a span that holds its start; tick() writes each span's time again,
// called by the page's 1 s loop, so no card is drawn again for it (the maintainer, 2026-10-21: "is it doing anything?").
const ownerUi = (() => {
  const PAGE = () => ({when, seconds: secondsSince, span, local: LOCAL_PAGE});   // read when drawn: the gallery has none
  const minutes = (v, at) => Math.max(0, Math.round(v.seconds(at) / 60));
  const ONIT = /\bon it( ·)? (\d+ (?:s|min|h|d|w))\b/;   // the words of an owner's clock, in a line
  const clock = (since, text) => `<span data-tick="${esc(since)}">${text}</span>`;
  const ticking = (escaped, since) => since ? escaped.replace(ONIT, (all, dot, time) => all.replace(time, clock(since, time))) : escaped;
  function tick(root = document, v = PAGE()) {          // each clock's time, from its start; the text only (textTo: only when it differs)
    root.querySelectorAll("[data-tick]").forEach(el => textTo(el, v.span(v.seconds(el.dataset.tick))));
  }
  const nudged = (v, o) => o.nudged ? ` · nudged at ${v.when(o.nudged)}` : "";
  const WORDS = {                                       // each owner kind: its pieces (a string, or {session} drawn as its link) and its tone
    "sent": (o, v) => [["Sent to ", {session: o.who}, ` at ${v.when(o.at)}`], ""],
    "on it": (o, v) => [[{session: o.who}, ` is on it · ${v.span(v.seconds(o.since))}`], ""],
    "not mine": (o, v) => [[{session: o.who}, ` says not mine, ${v.when(o.at)}${(o.acts || o.comment) && o.why ? `: "${o.why}"` : ""}`], "amber"],
    "approval": () => [["Waits for your approval in its window"], "amber"],
    "stuck": (o, v) => [[`Stuck ${minutes(v, o.since)} min: `, {session: o.who}, ` has not answered${nudged(v, o)}`], "red"],
    "review stuck": (o, v) => [[`Stuck ${minutes(v, o.since)} min: the review has not answered${nudged(v, o)}`], "red"],
    "waits": () => [["Waits for a session"], ""],
  };
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const CHECK = "check:";                               // a check's item id: "check:<name>" (bin/thread/)
  const checkId = c => CHECK + c.name;                  // also the check's word under it (ui/ci/)
  const isCheck = id => id.startsWith(CHECK);
  const tellOf = pr => (pr.thread || {}).tell || {};
  const candidates = t => (t.menu || []).filter(one => one.session && one.session !== t.session);   // the sessions an item may go to: yours in the repo's clones (bin/devsession/devsession.py switchable())
  const sessions = list => list.map(one => ({value: one.session, label: one.name}));
  const owned = (pr, ids, label) => `data-owner-pick="${esc(keyOf(pr))}" data-ids="${esc(ids.join(","))}" aria-label="${esc(label)}"`;
  const pick = (pr, ids, label) => {                    // a box of the candidates; none: nothing to pick
    const list = candidates(tellOf(pr));
    return list.length ? dropdown.box(sessions(list), list[0].session, owned(pr, ids, label), "plain") : "";
  };
  const link = (what, pr, ids, text, title) => `<button class="olink" data-owner-do="${what}" data-owner="${esc(keyOf(pr))}" data-ids="${
    esc(ids.join(","))}" title="${esc(title)}">${esc(text)}</button>`;
  const started = t => t.state === "started" || t.ours;   // a window PR Watch started (bin/sessions/ says so: ours)
  const ACTS = {                                        // the moves under the first item of a kind
    approval: (pr, o) => started(tellOf(pr)) ? link("term", pr, o.ids, "Open terminal", "Its window here: answer what it asks") : "",
    stuck: (pr, o) => started(tellOf(pr)) ? link("term", pr, o.ids, "Open its window", "Its window here: see why it does not answer") : "",
    "not mine": (pr, o) => {
      const choose = pick(pr, o.ids, "The session they go to");
      return choose ? choose + link("give", pr, o.ids, o.ids.length === 1 ? "Send it there" : `Send these ${o.ids.length} there`, "That session runs the PR from now on, and gets these now") : "";
    },
  };
  const noSession = pr => !(pr.live || []).some(l => l.fix) && ["ended", "none"].includes(tellOf(pr).state);   // nobody to tell: never started, ended or lost, and no fix session lives on it
  const yours = pr => pr.state === "your_call" && teamUi.open(pr).length > 0;   // in Your call with a comment open: its row says the call once and carries begin()
  function start(pr, view = PAGE()) {                   // a PR with no session: "Start a fix session" (Auto-fix, in the PR's worktree, staged work and all), and the sessions to give it to
    if (!view.local || !noSession(pr)) return "";
    const choose = pick(pr, [], "The session to give it to");
    return link("start", pr, [], "Start a fix session", "PR Watch starts a session for this PR at its next check, in the PR's worktree with its staged work")
      + (choose ? choose + link("give", pr, [], `Give #${pr.number} to it`, "That session runs the PR from now on, and gets its findings now") : "");
  }
  const begin = (pr, view) => (html => html && `<div class="owneracts">${html}</div>`)(yours(pr) ? "" : start(pr, view));   // under the fold; in Your call the row has it

  // the end of a first item's line, on the Mac: where its move is. The session's name is in the card's sentence, over every part
  const WHERE = {stuck: pr => candidates(tellOf(pr)).length ? "switch the session above" : ""};

  function line(pr, o, v) {                             // an owner's line, and its moves on the Mac
    const [pieces, tone] = (WORDS[o.kind] || (() => [[], ""]))(o, v);
    if (!pieces.length) return "";
    const asks = v.local && o.acts, where = asks && WHERE[o.acts] ? WHERE[o.acts](pr) : "";
    const words = [...pieces, where && ` · ${where}`].filter(Boolean).map(piece => typeof piece === "string" ? esc(piece)
      : sessionLink.text({id: piece.session, name: piece.session})).join("");
    const moves = asks && ACTS[o.acts] ? ACTS[o.acts](pr, o) : "";
    return `<div class="ownerline${tone ? " " + tone : ""}">${ticking(words, o.since)}</div>${
      moves ? `<div class="owneracts">${moves}</div>` : ""}`;
  }
  const html = (pr, id, view) => {                      // under a finding (its id) or a check ("check:<name>")
    const o = ((pr.thread || {}).owners || {})[id];
    return o ? line(pr, o, view || PAGE()) : "";
  };
  function rerun(c, v) {                                // PR Watch's one re-run of a red required check
    const r = c.rerun;
    if (!r.ok) return `<div class="ownerline amber">PR Watch could not run it again: ${esc(r.why || "GitHub refused")}</div>`;
    const again = c.at && c.at > r.at;                   // it ended after the re-run: it failed again
    return `<div class="ownerline${again ? " red" : ""}">PR Watch ran it again at ${esc(v.when(r.at))} · ${again ? "failed again" : "running"}</div>`;
  }
  const check = (pr, c, view) => (c.rerun && c.rerun.by !== "you" ? rerun(c, view || PAGE()) : "") + html(pr, checkId(c), view);   // yours: on the check's line (ui/ci/)
  const STUCK = ["stuck", "review stuck"];
  const movable = pr => Object.entries((pr.thread || {}).owners || {}).filter(([, o]) => o.kind !== "review stuck" && !o.comment).map(([id]) => id);   // one session per PR: a switch sends the findings and checks it holds (a teammate's comment goes by its own words)
  const stuckWord = (what, min) => `${what} · stuck ${min} min`;   // the row's word: "2 findings · stuck 22 min" (also ui/minemove/)
  function over(pr, s, view) {                          // s: the card's state; an item stuck: red, "2 findings · stuck 22 min"
    const late = Object.values((pr.thread || {}).owners || {}).filter(o => STUCK.includes(o.kind));
    if (!late.length) return s;
    const v = view || PAGE(), longest = Math.max(...late.map(o => minutes(v, o.since)));
    const word = s.kind === "findings" ? stuckWord(s.word.split(" · ")[0], longest) : s.kind === "clean" ? `Stuck ${longest} min` : s.word;   // a calm card's "Nothing open" gives way
    return Object.assign({}, s, {word, colour: "red", needs: true, rank: Math.min(s.rank, 1)});
  }

  function bind(root, prs) {                            // the moves, after the cards are drawn
    const prOf = key => prs.find(p => keyOf(p) === key);
    const give = (pr, box, ids) => {                    // to the session its box holds
      const one = candidates(tellOf(pr)).find(s => s.session === box.value);
      if (one) act("thread-tell", null, {repo: pr.repo, pr: pr.number, do: "give", session: one.session, name: one.name, ids});
    };
    root.querySelectorAll("[data-owner-do]").forEach(button => button.onclick = () => {
      const pr = prOf(button.dataset.owner), ids = button.dataset.ids.split(",").filter(Boolean);
      if (!pr) return;
      if (button.dataset.ownerDo === "term") openTerminal({dataset: {term: keyOf(pr), dev: "1"}, textContent: "Open its window"});
      else if (button.dataset.ownerDo === "start") act("thread-tell", button, {repo: pr.repo, pr: pr.number, do: "start"});
      else give(pr, button.parentElement.querySelector("[data-owner-pick]"), ids);
    });
  }

  const ago = min => new Date(Date.now() - min * 60000).toISOString().replace(/\.\d+Z$/, "Z");   // the gallery's times
  const card = (owners, tell = {}) => ({repo: "web", number: 199, thread: {owners, tell: Object.assign({state: "telling",
    session: "s12", name: "API-12-web-199-fix", also: [], menu: [{session: "s7", name: "API-7-web-mine", branch: "main"}]}, tell)}});
  const view = {when: () => "15:12", seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => "3 min", local: true};
  const shown = (pr, ids) => ids.map(id => `<div class="finding">${html(pr, id, view)}</div>`).join("");
  const stuck = {kind: "stuck", who: "API-12-web-199-fix", since: ago(22), nudged: ago(12)};
  const refused = {kind: "not mine", who: "API-7-web-mine", at: ago(40), why: "#199 is API-12's PR"};
  const prompted = {kind: "approval", who: "API-12-web-199-fix", since: ago(30)};
  return Object.assign(part("owner", {frame: "panel", draw: (el, {pr, ids}) => { el.innerHTML = shown(pr, ids); }, states: {
    "sent, then on it": {pr: card({f5: {kind: "sent", who: "API-12-web-199-fix", at: ago(3)}, f6: {kind: "on it", who: "API-12-web-199-fix", since: ago(3)}}),
      ids: ["f5", "f6"]},
    "stuck: its window, and where to switch": {pr: card({f5: Object.assign({}, stuck, {acts: "stuck", ids: ["f5", "f6"]}), f6: stuck}, {state: "started"}),
      ids: ["f5", "f6"]},
    "waits for your approval": {pr: card({f5: Object.assign({}, prompted, {acts: "approval", ids: ["f5", "f6"]}), f6: prompted},
      {state: "started"}), ids: ["f5", "f6"]},
    "not mine, asks where": {pr: card({f1: Object.assign({}, refused, {acts: "not mine", ids: ["f1", "f5", "f6"]}), f5: refused, f6: refused},
      {name: "API-7-web-mine", session: "s7", state: "not mine", menu: [{session: "s12", name: "API-12-web-199-fix", branch: "main"},
        {session: "s9", name: "API-9-web-mine", branch: "main"}]}), ids: ["f1", "f5", "f6"]},
    "nobody claimed it": {pr: card({f1: {kind: "waits", acts: "nobody", ids: ["f1", "f5"]}, f5: {kind: "waits"}}, {state: "none", session: null,
      name: null, menu: [{session: "s12", name: "API-12-web-199-fix", branch: "main"}, {session: "s7", name: "API-7-web-mine",
        branch: "main"}]}), ids: ["f1", "f5"]},
    "the review is stuck": {pr: card({f2: {kind: "review stuck", since: ago(21), nudged: ago(11)}}), ids: ["f2"]},
  }}), {html, check, checkId, isCheck, bind, begin, start, yours, noSession, over, ticking, clock, tick, candidates, movable, stuckWord, started, minutes, STUCK, view: PAGE});
})();
