// ---------- A running ticket's group on My PRs as a card: drawn with the PR card's parts ----------
// The maintainer, 2026-10-16: "My PRs should be grouped by ticket" (mockups/ticket-card4); 2026-10-26: "wtf is this, I thought
// we have discussed consistency in fonts and sizes", then "Use the PR card's parts" (mockups/card-type-roles/fixed.png). A
// group whose step is on (ui/ticketgroups/ passes it: info.running and info.card, bin/tickets/card.py's words) is
// one card on the band's surface, in the ticket's tint: the PR card's row (ui/prrow/), its title "[KEY] title" on one line
// and the card's state beside it (who acts, its words under it); the byline: the repo, the key's link to Jira, the count
// of its PRs, "fully automatic" and "My tickets" (the button of ui/tabjump/, right after the key, a jump to its row there when the tab lists the ticket); then
// the Read-Plan-Build-Test-PR steps (ui/minestrip/; only with no PR yet), then its parts: In its window (Claude Code's
// question, answered there), Question (the ticket session's own question: the answer box and Send of ui/ticketcard/'s Questions,
// as on My tickets; mount() draws it into the part's placeholder), the PRs' cards (a story's, under its subtask lines, no label), Plan (its criteria; with no PR
// yet) as a Review row's line; and the bar (ui/cardbar/): Chat (the placeholder ui/ticketchat/ fills; it opens the chat
// beside the card, ui/sidechat/), Open terminal (on the Mac, while it runs) and Stop (while its step can stop). Stop is the page's to send, after
// it asks: bind() hands it the ticket's key. The key's link opens Jira, there is no other. The page's esc and ask.
const groupCard = (() => {
  const STAGE = {done: "done", you: "you", run: "run"};   // a step's state as the strip's: anything else is ahead
  const stages = steps => (steps || []).map(s => ({name: s.name, state: STAGE[s.state] || "wait", fact: s.words || ""}));
  const strip = steps => !steps || !steps.length ? "" : `<div class="mstrip ticket" role="list" aria-label="Where it stands">${stages(steps).map(st => mineStrip.stage(st, {})).join("")}</div>`;
  const KIND = {you: "you", run: "run"};                // card.py's whose move, as the row's mark: amber yours, blue its, else a hollow ring

  // the plan's criteria of a session with no PR yet, each with its status, as the Review row of a PR's card
  function plan(c) {
    const list = c.criteria || [], head = more => `<div class="mrrow"><span class="mrhead">Plan</span>${more}</div>`;
    if (!list.length) return c.empty ? `<div class="mreview">${head(`<span class="tgdim">${esc(c.empty)}</span>`)}</div>` : "";
    return `<div class="mreview">${head("")}<div class="mrbody">${list.map((one, n) => `<div>${n + 1}. ${esc(one.text)}${
      one.status ? ` <span class="tgdim">· ${esc(one.status)}</span>` : ""}</div>`).join("")}</div></div>`;
  }

  // the ticket session's buttons and question, also on a one-PR ticket's card (ui/minecard/); cls: the button's class
  const terminal = (key, cls) => `<button class="${cls}" data-term="${esc(key)}" data-ticket="${esc(key)}" data-title="${esc(key)}: PR Watch's session on it"
    title="Its session's window in a terminal here">Open terminal</button>`;
  const stop = (key, cls) => `<button class="${cls}" data-tgstop="${esc(key)}" title="Ends the ticket's session; its branch and plan stay">Stop</button>`;
  const asked = c => `${esc(c.dialog.text)} <span class="tgdim">Answer it in its window.</span>`;

  // the Question part of a ticket whose session asks (c.questions): an empty placeholder, mount() fills it; "" when it asks nothing
  const question = (c, key) => (c.questions || []).length ? mineParts.part("Question", `<div class="tgask" data-tgask="${esc(key)}"></div>`) : "";

  const chat = (key, running) => `<button class="linkbtn cbchat" data-chatkey="${esc(key)}"${running ? ' data-running="1"' : ""} hidden></button>`;
  const buttons = (c, key, local) => cardBar.html(key, {main: chat(key, true) + (local && c.term ? terminal(key, "linkbtn") : "") + (c.stop ? stop(key, "linkbtn danger stop") : "")});

  // g: the group ({key, xs}); info: its ticket's group (bin/tickets/groups.py); p: {state: {owner, say, tone}: whose move it is
  // and the words (ui/ticketgroups/), prs: the PRs' cards, count: "2 PRs", jira: its link, local: the page runs on the
  // Mac}. With PRs (a story) its subtask lines and their cards are the card; without, the steps and the plan
  function html(g, info, p) {
    const c = info.card, key = g.key, repo = (c.repo || {}).name, prs = g.xs.length > 0, sep = ' <span class="msep">·</span> ';
    const notes = [p.jira, info.listed && `<a class="small tabjump" href="#my-tickets/${esc(key)}">My tickets</a>`, p.count,
      (c.prs || {}).full && "fully automatic"].filter(Boolean).join(sep);
    const state = prRow.why(`<span class="state">${esc(p.state.owner.replace(/:$/, ""))}</span>`) + (p.state.say ? `<div class="mwhen">${esc(p.state.say)}</div>` : "");
    const row = prRow.html({title: info.title ? `[${key}] ${info.title}` : key, repo: repo || ""}, {kind: KIND[p.state.tone] || "idle", state, number: "",
      notes: repo ? sep + notes : " " + notes});
    return `<section class="tgroup tgcard" id="ticket-${esc(key)}" data-ticket="${esc(key)}"><div class="top">${row}</div>${
      prs ? "" : strip(c.steps)}${
      c.dialog ? mineParts.part("In its window", asked(c)) : ""}${question(c, key)}${
      prs ? `<div class="tgprs-in">${p.prs}</div>` : ""}${
      prs ? "" : plan(c)}${buttons(c, key, p.local)}</section>`;
  }

  // Stop asks first, as a review's does; a My tickets row's Stop (ui/ticketcard/) asks the same
  const askStop = async key => await ask({title: `Stop the session on ${key}?`, sub: "Its session ends. Its PRs stay open.",
    buttons: [{label: "Cancel", value: "cancel"}, {label: "Stop", value: "stop", danger: true}], focus: "cancel"}) === "stop";
  const bind = (root, onStop) => root.querySelectorAll("[data-tgstop]").forEach(button => {
    button.onclick = async () => {
      const key = button.dataset.tgstop;
      if (!await askStop(key)) return;
      button.disabled = true; onStop(key);
    };
  });

  // Question's boxes: your answers and presses are ui/answerbox/answerbook.js's, the same book as on My tickets. onAct(key, act, more) of
  // mount()'s `on` posts a press and answers {ok, message}.
  const {render} = htmPreact, h = htmPreact.html;
  let last = null;                                      // the last {root, tickets, on}, drawn again after a press
  answerBook.watch(() => { if (last) mount(last.root, last.tickets, last.on); });
  // root: where the Question placeholders are; tickets: the groups' read; on: {onAct}
  function mount(root, tickets, on) {
    last = {root, tickets, on};
    root.querySelectorAll("[data-tgask]").forEach(el => {
      const key = el.dataset.tgask, qs = ((tickets[key] || {}).card || {}).questions || [];
      render(h`<${ticketCard.Questions} qs=${qs} own=${key} sent=${answerBook.sentFor} busy=${!!answerBook.busy()}
        onAnswer=${answerBook.sendAnswer(on.onAct)} onMark=${answerBook.markRound(on.onAct)} why=${q => answerBook.why(q.key)}/>`, el);
    });
  }

  return {html, bind, mount, question, terminal, stop, asked, chat, askStop};
})();
