// ---------- A ticket's card: what PR Watch's own session on it does, opened under its row on My tickets ----------
// bin/tickets/card.py writes every word; this draws them in the card's named parts. The state sentence and whose move
// it is (amber yours, blue its); Question: each question, your answer box and Send (from the phone too, ui/answerbox/),
// under its ticket's key when a story's session asks under its subtasks' keys; In its window: Claude Code's own
// question dialog open in its window, each choice a button that answers it there;
// once you send, "Your answer: … · sending…" in the box's place at once, then the server's line ("Your answer: …",
// "· approve it in its session" while Claude Code holds it); one refused brings the box back with your words and the
// reason under it, red (ui/mytickets/ keeps both while the card folds). Steps: done green with ✓, the current one
// amber or blue; Its PRs: the Fully automatic switch Start's dialog set (c.prs; flipped, it presses "auto"), its
// line under it; Repo: the repo and why, what else it needs, and its session in each other repo (c.parts);
// Acceptance: each criterion of its plan with its status; Jira comments: what your account posted for the story and its subtasks (ui/jiracomments/), closed;
// then the buttons: Stop while it runs, and in its place (first, the same width) the row's Resume once it ended; the
// row's Build it (on a phone, where the row has no room for it), Open terminal (on the Mac, while its session
// runs), Open in Jira. A ticket whose session runs (r.onPrs, the link to its card on My PRs) has only a short card
// here: "Its work goes on in My PRs. On My PRs ›", Its PRs (Fully automatic), Jira comments and Open in Jira; the rest
// of this card is the My PRs card's (ui/groupcard/).
// A part of My tickets' plugin: ui/tickettab/ fetches it with ui/mytickets/ (dashboard/pages.py's LATER).
// Look: specs/mytickets-design.png, its first ticket opened (mockups/mytickets2, extra.css .tcard and its parts).
const ticketCard = (() => {
  const {html, render} = htmPreact;
  const named = (name, body) => html`<div class="tpart"><b>${name}</b>${body}</div>`;
  const step = s => html`<span class=${s.state === "done" ? "done" : s.state ? "now " + s.state : ""}>${
    s.name}${s.state === "done" ? " ✓" : ""}</span>`;

  // Question: each question (under its key when it is not the row's, or one of several), then the server's line of
  // your answer, or yours on its way ("sending…"), or the box (your words and why back in it when a send was
  // refused, the server's q.unsent after a reload); a new question gets a new box. Each draft the question names
  // (q.drafts) folds under it with its text and Copy (ui/draftfold/)
  const said = text => html`<p class="tq tdim tsaid">${text}</p>`;
  const question = (q, keyed, sent, busy, onAnswer) => html`<div class="tqone" data-q=${q.key}>${keyed &&
    html`<div class="tdim">${q.key}</div>`}<p class="tq">${q.text}</p>${(q.drafts || []).map(d =>
    html`<${draftFold.DraftFold} key=${d.key + "/" + d.name} k=${d.key} name=${d.name}/>`)}${q.answer ? said(q.answer)
    : sent && !sent.why ? said(`Your answer: ${sent.text} · sending…`)
    : html`<${answerBox.AnswerBox} key=${q.key + ":" + q.text} text=${sent ? sent.text : q.unsent || ""} why=${sent ? sent.why : ""}
      busy=${busy} onSend=${text => onAnswer(q, text)}/>`}</div>`;
  // In its window: the dialog's question ("1 of 2" of several), each choice a button; one of several choices is
  // answered in the window
  const dialog = (d, busy, onChoose) => html`<div><p class="tq">${d.text}${d.of > 1 && html` <span class="tdim">· ${
    d.n + 1} of ${d.of}</span>`}</p>${d.multi ? html`<div class="tdim">${d.choices.join(" · ")} · several choices: answer it
    in its window</div>` : html`<div class="tchoices">${d.choices.map((label, n) => html`<button class="small"
    disabled=${busy} onClick=${() => onChoose(d, n)}>${label}</button>`)}</div>`}</div>`;

  // Its PRs: the Fully automatic switch, slim as a flow's (the card's own press, bin/tickets/autoswitch.py), what off means
  const itsPrs = (prs, busy, onAct) => named("Its PRs", html`<div class="tk-auto"><label class="switch small wordsfirst"><input
    type="checkbox" checked=${prs.full} disabled=${busy} aria-label="Fully automatic"
    onChange=${e => onAct("auto", {on: e.currentTarget.checked})}/><span class="track"></span><span>Fully automatic</span></label>
    <div class="tdim">${prs.line}</div></div>`);

  // c: the row's card; r: its row (key, url, button); busy: a press waits; local: the page runs on the Mac;
  // onAct(act, more): a press ("stop", "auto" with {on}, or the row's own); onTerm(button): Open terminal; sent(q): your answer {text, why} to
  // question q on its way (no why) or refused, or null; onAnswer(q, text): Send; onChoose(dialog, n): a choice;
  // stamp: changes when the tab's read does (its Jira comments read again); readComments: theirs, the server's by default
  // Stop, then the row's own counterpart (Resume) in its place: one slot, first, so nothing before it comes or goes
  const slot = (c, r, busy, onAct) => c.stop ? html`<button class="small danger" disabled=${busy}
    onClick=${() => onAct("stop")}>Stop</button>` : r.button && !r.button.primary && html`<button class="small"
    disabled=${busy} onClick=${() => onAct(r.button.act)}>${r.button.label}</button>`;

  function TicketCard({c, r, busy, local, onAct, onTerm, sent, onAnswer, onChoose, stamp, readComments}) {
    if (r.onPrs) return html`<div class="tkcard" data-key=${r.key}>
      <p class="tsay">Its work goes on in My PRs. <a class="tkonprs" href=${r.onPrs}>On My PRs ›</a></p>
      ${c.prs && itsPrs(c.prs, busy, onAct)}
      <${jiraComments.JiraComments} k=${r.key} stamp=${stamp} read=${readComments}/>
      <div class="tbtns"><button class="small" onClick=${() => window.open(r.url, "_blank", "noopener")}>Open in Jira</button></div>
    </div>`;
    const qs = c.questions || [], keyed = qs.length > 1 || qs.some(q => q.key !== r.key);
    return html`<div class="tkcard" data-key=${r.key}>
      <p class="tsay">${c.say} <span class=${"towner " + c.tone}>${c.owner}</span></p>
      ${c.dialog && named("In its window", dialog(c.dialog, busy, onChoose))}
      ${qs.length > 0 && named("Question", html`<div class="tqs">${qs.map(q => question(q, keyed, sent(q), busy, onAnswer))}</div>`)}
      ${named("Steps", html`<div class="tsteps">${c.steps.map(step)}${c.untested && html`<span class="tdim">${c.untested}</span>`}</div>`)}
      ${c.prs && itsPrs(c.prs, busy, onAct)}
      ${named("Repo", html`<div>${c.repo.name} ${c.repo.why && html`<span class="tdim">· ${c.repo.why}</span>`}${
        c.repo.needs && html`<div class="tdim">${c.repo.needs}</div>`}${(c.parts || []).map(p =>
        html`<div class="tdim">${p.repo} · its session ${p.state === "started" ? "runs" : p.why || p.state}</div>`)}</div>`)}
      ${named("Acceptance", c.criteria.length ? html`<div class="tac">${c.criteria.map((one, n) => html`<div>${n + 1}. ${
        one.text}${one.status && html` <span class="tdim">· ${one.status}</span>`}</div>`)}</div>` : html`<div class="tdim">${c.empty}</div>`)}
      <${jiraComments.JiraComments} k=${r.key} stamp=${stamp} read=${readComments}/>
      <div class="tbtns">
        <span class="tslot">${slot(c, r, busy, onAct)}</span>
        ${r.button && r.button.primary && html`<button class="small primary rowact" disabled=${busy}
          onClick=${() => onAct(r.button.act)}>${r.button.label}</button>`}
        ${local && c.term && html`<button class="small" data-term=${r.key} data-ticket=${r.key}
          data-title=${`${r.key}: PR Watch's session on it`} onClick=${event => onTerm(event.currentTarget)}>Open terminal</button>`}
        <button class="small" onClick=${() => window.open(r.url, "_blank", "noopener")}>Open in Jira</button>
      </div>
    </div>`;
  }

  const draw = (el, {c, r, busy = false, local = true, onAct = () => {}, onTerm = () => {}, sent = null,
    onAnswer = () => {}, onChoose = () => {}, stamp, readComments}) => render(html`<${TicketCard} c=${c} r=${r} busy=${busy}
      local=${local} onAct=${onAct} onTerm=${onTerm} sent=${() => sent} onAnswer=${onAnswer} onChoose=${onChoose}
      stamp=${stamp} readComments=${readComments}/>`, el);

  // the samples, for the gallery here and on My tickets: asks you, plan ready, answered, held, building, ended
  const steps = (at, tone) => ["Read", "Plan", "Build", "Test", "PR"].map((name, n) => ({name,
    state: n < at ? "done" : n === at ? tone : ""}));
  const card = more => Object.assign({questions: [], dialog: null, untested: "", prs: {full: false,
    line: "From the dialog at Start. Off: its PRs wait for you in My PRs."}, repo: {name: "payments", why: "from the parent's PRs",
    needs: ""}, criteria: [], empty: "", term: true, stop: true}, more);
  const criteria = (...statuses) => ["A cancelled order is refunded its gifts at price", "A cancelled order closes its orders",
    "Settled gifts are never settled twice", "A void shows in the gift's history"].slice(0, statuses.length)
    .map((text, n) => ({text, status: statuses[n]}));
  const samples = {
    asks: card({say: "It asks you one question before it plans the build.", owner: "Yours to answer.", tone: "you",
      questions: [{key: "API-191", text: "Which order states count as void: only Voided, or Cancelled too? The ticket "
        + "says \"void\", the parent API-100 lists both.", answer: null}], steps: steps(1, "you"), criteria: criteria("", "", "")}),
    ready: card({say: "Its plan is ready: 4 criteria. Build it starts the build.", owner: "Yours to decide.", tone: "you",
      steps: steps(2, "you"), criteria: criteria("", "", "", "")}),
    answered: card({say: "It has your answer and goes on.", owner: "Its move.", tone: "run", steps: steps(1, "run"),
      questions: [{key: "API-191", text: "Which order states count as void?",
        answer: "Your answer: Both, Voided and Cancelled"}],
      criteria: criteria("", "", "")}),
    held: card({say: "Your answer waits for your approval in its session.", owner: "Yours to approve.", tone: "you",
      steps: steps(1, "you"), questions: [{key: "API-191", text: "Which order states count as void?",
        answer: "Your answer: Both, Voided and Cancelled · approve it in its session"}], criteria: criteria("", "", "")}),
    building: card({say: "It runs the repo's tests.", owner: "Its move.", tone: "run", steps: steps(3, "run"),
      prs: {full: true, line: "From the dialog at Start. Off: its PRs wait for you in My PRs."},
      repo: {name: "payments", why: "from the parent's PRs", needs: ""},
      parts: [{repo: "platform", state: "started", why: ""}],
      criteria: criteria("done", "done", "done", "test written")}),
    subtasks: card({say: "It asks you 2 questions.", owner: "Yours to answer.", tone: "you", steps: steps(1, "you"),
      questions: [{key: "API-191", text: "Lock timeout: keep 30 s (A) or make it a setting (B)?", answer: null},
        {key: "API-194", text: "Does the retry count the first try?", answer: null}], criteria: criteria("", "")}),
    dialog: card({say: "It asks you in its window: pick an answer.", owner: "Yours to answer.", tone: "you",
      steps: steps(2, "you"), dialog: {id: "toolu_1", n: 0, of: 1, text: "Which branch should the PR target?",
        header: "Base", choices: ["main", "release/2.4", "the parent's branch"], multi: false},
      criteria: criteria("", "", "")}),
    ended: card({say: "Its session ended: exited with status 1. Its branch, worktree and plan stay.",
      owner: "Yours to resume.", tone: "you", steps: steps(0, "you"), empty: "No plan yet.", term: false, stop: false}),
  };
  const row = {key: "API-191", url: "#", button: null};
  const quiet = () => Promise.resolve({ok: true, rows: []});   // the gallery reads no Jira: none posted
  const shown = states => Object.fromEntries(Object.entries(states).map(([name, props]) => [name, {readComments: quiet, ...props}]));
  return Object.assign(part("ticketcard", {draw, frame: "ticketcard-frame", states: shown({
    "asks you": {c: samples.asks, r: row},
    "plan ready": {c: samples.ready, r: Object.assign({}, row, {button: {label: "Build it", act: "build", primary: true}})},
    "your answer sending": {c: samples.asks, r: row, busy: true, sent: {text: "Both, Voided and Cancelled"}},
    "your answer sent": {c: samples.answered, r: row},
    "your answer held": {c: samples.held, r: row},
    "your answer refused": {c: samples.asks, r: row, sent: {text: "Both, Voided and Cancelled",
      why: "Its session did not get your answer: the session is gone: no process of it runs"}},
    "asks under its subtasks' keys": {c: samples.subtasks, r: row},
    "a question in its window": {c: samples.dialog, r: row},
    "building, a second repo": {c: samples.building, r: row},
    "its session ended": {c: samples.ended, r: row},
    "on the phone: no terminal": {c: samples.asks, r: row, local: false},
  })}), {TicketCard, samples});
})();
