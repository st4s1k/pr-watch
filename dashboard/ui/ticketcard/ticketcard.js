// ---------- A ticket's card: what PR Watch's own session on it does, opened under its row on My tickets ----------
// A row whose card holds something opens it with a click (ui/mytickets/; holds(r)): one rounded surface whose top is the row, the parts inside it,
// each a small muted heading over full-width content, no label column. It says no state sentence: the row's owner
// line does (bin/tickets/card.py writes every word). In order: Subtasks · N (ui/ticketsubs/; the jumps "My PRs" and
// "Steps" are on the row, ui/mytickets/); for a ticket whose session has not handed over to My PRs: In its window:
// Claude Code's own question dialog open in its window, each choice a button that answers it there; Question: each
// question, your answer box and Send (from the phone too, ui/answerbox/), under its ticket's key when a story's session
// asks under its subtasks' keys; once you send, "Your answer: … · sending…" in the box's place at once, then the
// server's line ("Your answer: …", "· approve it in its session" while Claude Code holds it); one refused brings the
// box back with your words and the reason under it, red (ui/mytickets/ keeps both while the card folds); Steps: done
// green with ✓, the current one amber or blue; Repo: the repo and why, what else it needs, and its session in each other
// repo (c.parts); Acceptance: each criterion of its plan with its status. Then, while a session holds the ticket, Flow:
// the Fully automatic switch Start's dialog set (c.prs; flipped, it presses "auto") and a "?" whose hover says what off
// means; then the
// buttons (a To Do ticket of a future sprint opens with one muted line, r.later: when Plan would take it, and that Start does it now), none when there is none to show: Stop while it runs (a story: while one of its subtasks does, r.stop; it halts the rest), and in its place (first, the same width) the row's
// Resume once it ended; the row's Build it (on a phone, where the row has no room for it), Open terminal (on the Mac,
// while its session runs); the key on the row opens Jira. A ticket with no session of PR Watch's has no c: Subtasks
// only. The comments are the side column's (ui/jiracomments/). A ticket whose session runs (r.onPrs, the jump to its card on My PRs) has only a short card: Subtasks; the rest of it (the switch, Open terminal, Stop) is the My PRs card's (ui/groupcard/).
// A part of My tickets' plugin: ui/tickettab/ fetches it with ui/mytickets/ (dashboard/pages.py's LATER).
// Steps, Repo and Acceptance draw only what the card gives (prw's card holds the Repo, the questions with the drafts they
// name, the dialog and the switch).
// Questions, the body of the Question part, is also drawn on a running ticket's My PRs card (ui/groupcard/).
// Look: ~/.pr-watch-dev/mockups/specs/ticket-redesign-accepted.png (mockups/ticket-redesign, A5).
const ticketCard = (() => {
  const {html, render} = htmPreact;
  const named = (name, body) => html`<div class="tpart"><b>${name}</b>${body}</div>`;   // a heading over full-width content
  const step = s => html`<span class=${s.state === "done" ? "done" : s.state ? "now " + s.state : ""}>${
    s.name}${s.state === "done" ? " ✓" : ""}</span>`;

  // Question: each question (under its key when it is not the row's, or one of several), then the server's line of
  // your answer, or yours on its way ("sending…"), or the box (your words and why back in it when a send was
  // refused, the server's q.unsent after a reload); a new question gets a new box. Each draft the question names
  // (q.drafts) folds under it with its text and Copy (ui/draftfold/); a round's fold under its own questions. When your
  // answer was a question, q.reply (the session's reply) shows above the question that opened again
  const said = text => html`<p class="tq tdim tsaid">${text}</p>`;
  // a round of questions (q.round: ui/answerround/): each with its recommended answer, Accept and Write your own
  const round = (q, busy, why, onMark) => html`<${answerRound.AnswerRound} q=${q} busy=${busy} why=${why(q)}
    onMark=${marks => onMark(q, marks)}/>`;
  const single = (q, sent, busy, onAnswer) => html`<p class="tq">${q.text}</p>${draftFold.folds(q.drafts)}${q.answer ? said(q.answer)
    : sent && !sent.why ? said(`Your answer: ${sent.text}${sent.done ? "" : " · sending…"}`)
    : html`<${answerBox.AnswerBox} key=${q.key + ":" + q.text} text=${sent ? sent.text : q.unsent || ""} why=${sent ? sent.why : ""}
      busy=${busy} onSend=${text => onAnswer(q, text)}/>`}`;
  const question = (q, keyed, sent, busy, onAnswer, onMark, why) => html`<div class="tqone" data-q=${q.key}>${keyed &&
    html`<div class="tdim">${q.key}</div>`}${q.reply && said(q.reply)}${q.round ? round(q, busy, why, onMark) : single(q, sent, busy, onAnswer)}</div>`;
  // the Question part's body: every question of qs, under its key when it is not own's (the ticket the card is for) or
  // one of several; the card on My PRs draws it too (ui/groupcard/)
  function Questions({qs, own, sent, busy, onAnswer, onMark, why}) {
    const keyed = qs.length > 1 || qs.some(q => q.key !== own);
    return html`<div class="tqs">${qs.map(q => question(q, keyed, sent(q), busy, onAnswer, onMark, why))}</div>`;
  }
  // In its window: the dialog's question ("1 of 2" of several), each choice a button; one of several choices is
  // answered in the window
  const dialog = (d, busy, onChoose) => html`<div><p class="tq">${d.text}${d.of > 1 && html` <span class="tdim">· ${
    d.n + 1} of ${d.of}</span>`}</p>${d.multi ? html`<div class="tdim">${d.choices.join(" · ")} · several choices: answer it
    in its window</div>` : html`<div class="tchoices">${d.choices.map((label, n) => html`<button class="small"
    disabled=${busy} onClick=${() => onChoose(d, n)}>${label}</button>`)}</div>`}</div>`;

  // the Fully automatic switch, slim as a flow's (the card's own press, bin/tickets/autoswitch.py), and a "?" (switchHelp)
  // on its words saying what it does and what off means; Flow is it under its heading
  const autoSwitch = (prs, busy, onAct) => html`<div class="tk-auto"><label class="switch small wordsfirst"><input
    type="checkbox" checked=${prs.full} disabled=${busy} aria-label="Fully automatic"
    onChange=${e => onAct("auto", {on: e.currentTarget.checked})}/><span class="track"></span><span>Fully automatic<${switchHelp.Circle}
    id="ticket_card_full"/></span></label></div>`;
  const flow = (prs, busy, onAct) => named("Flow", autoSwitch(prs, busy, onAct));
  // c: the row's card, none for a ticket PR Watch has no session on; r: its row (key, url, button, subtasks, onPrs); busy: a press waits; local: the page runs on the Mac;
  // onAct(act, more): a press ("stop", "auto" with {on}); onPress(): the row's own button (Start asks how far first);
  // onMove(subtask, yes): Move or Not now on a subtask's Jira move; onSub(subtask): its own button; onTerm(button): Open terminal; sent(q): your answer {text, why} to
  // question q on its way (no why) or refused, or null; onAnswer(q, text): Send; onMark(q, marks): a press on a round of
  // questions (marks: answerround.js's), why(q): the refusal of a press on q.key (a question's, a subtask's); onChoose(dialog, n): a choice;
  // stamp: changes when the tab's read does (its comments read again); readComments: theirs, the server's by default
  // Stop, then the row's own counterpart (Resume) in its place: one slot, first, so nothing before it comes or goes
  const slot = (c, r, busy, onAct, onPress) => (c && c.stop) || r.stop ? html`<button class="small danger" disabled=${busy}
    onClick=${async () => { if (await groupCard.askStop(r.key)) onAct("stop"); }}>Stop</button>` : r.button && !r.button.primary && html`<button class="small"
    disabled=${busy} onClick=${() => onPress()}>${r.button.label}</button>`;

  // what the card draws below: its Subtasks, the later line, or the session's parts while it is not on My PRs
  const holds = r => !!((r.subtasks && r.subtasks.length) || r.later || (r.card && !r.onPrs));

  function TicketCard({c, r, busy, local, onAct, onPress, onMove, onSub, onTerm, sent, onAnswer, onMark, why, onChoose, stamp, readComments}) {
    const got = jiraComments.useComments(r.key, stamp, readComments);   // the story's and its subtasks': one read
    const shown = !r.onPrs, stop = shown && slot(c, r, busy, onAct, onPress);   // none of the end buttons when a session runs
    const primary = shown && r.button && r.button.primary, term = shown && local && c && c.term;
    const qs = c ? c.questions || [] : [], full = c && !r.onPrs;
    return html`<div class="tkcard" data-key=${r.key}>
      ${r.later && html`<p class="tkhead tdim tklater">${r.later}</p>`}
      ${r.subtasks && html`<${ticketSubs.Part} r=${r} busy=${busy} onMove=${onMove} onSub=${onSub} comments=${got} why=${why}/>`}
      ${full && c.dialog && named("In its window", dialog(c.dialog, busy, onChoose))}
      ${full && qs.length > 0 && named("Question", html`<${Questions} qs=${qs} own=${r.key} sent=${sent} busy=${busy} onAnswer=${onAnswer} onMark=${onMark} why=${why}/>`)}
      ${full && c.steps && named("Steps", html`<div class="tsteps">${c.steps.map(step)}${c.untested && html`<span class="tdim">${c.untested}</span>`}</div>`)}
      ${full && c.repo && named("Repo", html`<div>${c.repo.name} ${c.repo.why && html`<span class="tdim">· ${c.repo.why}</span>`}${
        c.repo.needs && html`<div class="tdim">${c.repo.needs}</div>`}${(c.parts || []).map(p =>
        html`<div class="tdim">${p.repo} · its session ${p.state === "started" ? "runs" : p.why || p.state}</div>`)}</div>`)}
      ${full && c.criteria && named("Acceptance", c.criteria.length ? html`<div class="tac">${c.criteria.map((one, n) => html`<div>${n + 1}. ${
        one.text}${one.status && html` <span class="tdim">· ${one.status}</span>`}</div>`)}</div>` : html`<div class="tdim">${c.empty}</div>`)}
      ${c && c.prs && !r.onPrs && flow(c.prs, busy, onAct)}
      ${(stop || primary || term) && html`<div class="tbtns">
        <span class="tslot">${stop}</span>
        ${primary && html`<button class="small primary rowact" disabled=${busy}
          onClick=${() => onPress()}>${r.button.label}</button>`}
        ${term && html`<button class="small" data-term=${r.key} data-ticket=${r.key}
          data-title=${r.session || `${r.key} · Implementing`} onClick=${event => onTerm(event.currentTarget)}>Open terminal</button>`}
      </div>`}
    </div>`;
  }

  const draw = (el, {c, r, busy = false, local = true, onAct = () => {}, onPress = () => {}, onMove = () => {}, onSub = () => {},
    onTerm = () => {}, sent = null, onAnswer = () => {}, onMark = () => {}, why = () => "", onChoose = () => {}, stamp, readComments}) => render(html`<${TicketCard}
      c=${c} r=${r} busy=${busy} local=${local} onAct=${onAct} onPress=${onPress} onMove=${onMove} onSub=${onSub} onTerm=${onTerm} sent=${() => sent} onAnswer=${onAnswer} onMark=${onMark} why=${why} onChoose=${onChoose}
      stamp=${stamp} readComments=${readComments}/>`, el);

  // the samples, for the UI kit here and on My tickets: asks you, plan ready, answered, held, building, ended
  const steps = (at, tone) => ["Read", "Plan", "Build", "Test", "PR"].map((name, n) => ({name,
    state: n < at ? "done" : n === at ? tone : ""}));
  const card = more => Object.assign({questions: [], dialog: null, untested: "", prs: {full: false}, repo: {name: "payments", why: "from the parent's PRs",
    needs: ""}, criteria: [], empty: "", term: true, stop: true}, more);
  const criteria = (...statuses) => ["A cancelled order is refunded its gifts at price", "A cancelled order closes its orders",
    "Settled gifts are never settled twice", "A void shows in the gift's history"].slice(0, statuses.length)
    .map((text, n) => ({text, status: statuses[n]}));
  const samples = {
    asks: card({tone: "you", questions: [{key: "API-191", text: "Which order states count as void: only Voided, or Cancelled too? The ticket "
        + "says \"void\", the parent API-100 lists both.", answer: null}], steps: steps(1, "you"), criteria: criteria("", "", "")}),
    again: card({tone: "you", questions: [{key: "API-191", text: "Which order states count as void: only Voided, or Cancelled too?",
      answer: null, reply: "Both: the parent API-100 lists Voided and Cancelled."}], steps: steps(1, "you"), criteria: criteria("", "", "")}),
    round: card({tone: "you", steps: steps(1, "you"), criteria: criteria("", "", ""), questions: [{key: "API-191", text: "1. … 2. …",
      answer: null, left: 2, acceptAll: true, round: [
        {n: 0, text: "Which order states count as void?", recommended: "Voided and Cancelled", why: "The parent API-100 lists both.", said: ""},
        {n: 1, text: "Keep the old column?", recommended: "", why: "", said: ""}]}]}),
    roundDraft: card({tone: "you", steps: steps(1, "you"), criteria: criteria("", "", ""), questions: [{key: "API-191",
      text: "Post jira-comment-API-100.md on API-100 as it is?", answer: null, left: 1, acceptAll: true,
      drafts: [{key: "API-191", name: "jira-comment-API-100.md"}], round: [
        {n: 0, text: "Post jira-comment-API-100.md on API-100 as it is?", recommended: "Yes", why: "It answers their question.",
          said: "", drafts: [{key: "API-191", name: "jira-comment-API-100.md"}]}]}]}),
    ready: card({tone: "you", steps: steps(2, "you"), criteria: criteria("", "", "", "")}),
    answered: card({tone: "run", steps: steps(1, "run"),
      questions: [{key: "API-191", text: "Which order states count as void?",
        answer: "Your answer: Both, Voided and Cancelled"}],
      criteria: criteria("", "", "")}),
    held: card({tone: "you", steps: steps(1, "you"), questions: [{key: "API-191", text: "Which order states count as void?",
        answer: "Your answer: Both, Voided and Cancelled · approve it in its session"}], criteria: criteria("", "", "")}),
    building: card({tone: "run", steps: steps(3, "run"),
      prs: {full: true},
      repo: {name: "payments", why: "from the parent's PRs", needs: ""},
      parts: [{repo: "platform", state: "started", why: ""}],
      criteria: criteria("done", "done", "done", "test written")}),
    subtasks: card({tone: "you", steps: steps(1, "you"),
      questions: [{key: "API-191", text: "Lock timeout: keep 30 s (A) or make it a setting (B)?", answer: null},
        {key: "API-194", text: "Does the retry count the first try?", answer: null}], criteria: criteria("", "")}),
    dialog: card({tone: "you", steps: steps(2, "you"), dialog: {id: "toolu_1", n: 0, of: 1, text: "Which branch should the PR target?",
        header: "Base", choices: ["main", "release/2.4", "the parent's branch"], multi: false},
      criteria: criteria("", "", "")}),
    ended: card({tone: "you", steps: steps(0, "you"), empty: "No plan yet.", term: false, stop: false}),
  };
  const row = {key: "API-191", url: "#", button: null};
  const quiet = () => Promise.resolve({ok: true, rows: []});   // the UI kit reads no Jira: none posted
  const shown = states => Object.fromEntries(Object.entries(states).map(([name, props]) => [name, {readComments: quiet, ...props}]));
  return Object.assign(part("ticketcard", {kind: "card", note: "A ticket's card under its row.", draw, frame: "ticketcard-frame", states: shown({
    "asks you": {c: samples.asks, r: row},
    "plan ready": {c: samples.ready, r: Object.assign({}, row, {button: {label: "Build it", act: "build", primary: true}})},
    "a question asked again": {c: samples.again, r: row},
    "a round of questions": {c: samples.round, r: row},
    "a round that names a draft": {c: samples.roundDraft, r: row},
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
    "no session of PR Watch's on it": {c: null, r: row},
    "a ticket of a future sprint": {c: null, r: Object.assign({}, row, {later: "Starts by itself when Sprint 22 begins, Wed 28 Oct. Start does it now, the sprint stays."})},
    "a story whose subtask runs": {c: null, r: Object.assign({}, row, {stop: true, subtasks: [{key: "API-192", title: "Refunds: Find the lost parcels", url: "#", status: "In Progress", tone: "prog", now: null,
      turn: {place: "1st", text: ""}}]})},
    "a session that runs: the short card": {c: samples.building, r: Object.assign({}, row, {onPrs: "#my-prs/ticket/API-191"})},
  })}), {TicketCard, Questions, samples, holds});
})();
