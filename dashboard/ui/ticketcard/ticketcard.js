// ---------- A ticket's card: what PR Watch's own session on it does, opened under its row on My tickets ----------
// bin/tickets/card.py writes every word; this draws them in the card's named parts. The state sentence and whose move
// it is (amber yours, blue its); Question: the question, your answer box and Send (from the phone too, ui/answerbox/);
// once you send, "Your answer: … · sending…" in the box's place at once, then the server's line ("Your answer: …",
// "· approve it in its session" while Claude Code holds it); one refused brings the box back with your words and the
// reason under it, red (ui/mytickets/ keeps both while the card folds). Steps: done green with ✓, the current one
// amber or blue; Repo: the repo and why, and what else it needs; Acceptance: each criterion of its plan with its
// status; then the buttons: the row's Build it (on a phone, where the row has no room for it), Open terminal (on the
// Mac, while its session runs), Open in Jira, and Stop while it runs.
// A part of My tickets' plugin: ui/tickettab/ fetches it with ui/mytickets/ (dashboard/pages.py's LATER).
// Look: specs/mytickets-design.png, its first ticket opened (mockups/mytickets2, extra.css .tcard and its parts).
const ticketCard = (() => {
  const {html, render} = htmPreact;
  const named = (name, body) => html`<div class="tpart"><b>${name}</b>${body}</div>`;
  const step = s => html`<span class=${s.state === "done" ? "done" : s.state ? "now " + s.state : ""}>${
    s.name}${s.state === "done" ? " ✓" : ""}</span>`;

  // Question: the question, then the server's line of your answer, or yours on its way ("sending…"), or the box (your
  // words and why back in it when a send was refused); a new question gets a new box
  const said = text => html`<p class="tq tdim tsaid">${text}</p>`;
  const question = (q, sent, busy, onAnswer) => html`<div><p class="tq">${q.text}</p>${q.answer ? said(q.answer)
    : sent && !sent.why ? said(`Your answer: ${sent.text} · sending…`)
    : html`<${answerBox.AnswerBox} key=${q.text} text=${sent ? sent.text : ""} why=${sent ? sent.why : ""} busy=${busy}
      onSend=${onAnswer}/>`}</div>`;

  // c: the row's card; r: its row (key, url, button); busy: a press waits; local: the page runs on the Mac;
  // onAct(act): a press ("stop", or the row's own); onTerm(button): Open terminal; sent: your answer {text, why} on its
  // way (no why) or refused, or null; onAnswer(text): Send
  function TicketCard({c, r, busy, local, onAct, onTerm, sent, onAnswer}) {
    const q = c.question;
    return html`<div class="tkcard" data-key=${r.key}>
      <p class="tsay">${c.say} <span class=${"towner " + c.tone}>${c.owner}</span></p>
      ${q && named("Question", question(q, sent, busy, onAnswer))}
      ${named("Steps", html`<div class="tsteps">${c.steps.map(step)}${c.untested && html`<span class="tdim">${c.untested}</span>`}</div>`)}
      ${named("Repo", html`<div>${c.repo.name} ${c.repo.why && html`<span class="tdim">· ${c.repo.why}</span>`}${
        c.repo.needs && html`<div class="tdim">${c.repo.needs}</div>`}</div>`)}
      ${named("Acceptance", c.criteria.length ? html`<div class="tac">${c.criteria.map((one, n) => html`<div>${n + 1}. ${
        one.text}${one.status && html` <span class="tdim">· ${one.status}</span>`}</div>`)}</div>` : html`<div class="tdim">${c.empty}</div>`)}
      <div class="tbtns">
        ${r.button && r.button.primary && html`<button class="small primary rowact" disabled=${busy}
          onClick=${() => onAct(r.button.act)}>${r.button.label}</button>`}
        ${local && c.term && html`<button class="small" data-term=${r.key} data-ticket=${r.key}
          data-title=${`${r.key}: PR Watch's session on it`} onClick=${event => onTerm(event.currentTarget)}>Open terminal</button>`}
        <button class="small" onClick=${() => window.open(r.url, "_blank", "noopener")}>Open in Jira</button>
        ${c.stop && html`<button class="small danger" disabled=${busy} onClick=${() => onAct("stop")}>Stop</button>`}
      </div>
    </div>`;
  }

  const draw = (el, {c, r, busy = false, local = true, onAct = () => {}, onTerm = () => {}, sent = null,
    onAnswer = () => {}}) => render(html`<${TicketCard} c=${c} r=${r} busy=${busy} local=${local} onAct=${onAct} onTerm=${onTerm} sent=${sent}
      onAnswer=${onAnswer}/>`, el);

  // the samples, for the gallery here and on My tickets: asks you, plan ready, answered, held, building, ended
  const steps = (at, tone) => ["Read", "Plan", "Build", "Test", "Draft PR"].map((name, n) => ({name,
    state: n < at ? "done" : n === at ? tone : ""}));
  const card = more => Object.assign({question: null, untested: "", repo: {name: "payments", why: "from the parent's PRs",
    needs: ""}, criteria: [], empty: "", term: true, stop: true}, more);
  const criteria = (...statuses) => ["A cancelled order is refunded its gifts at price", "A cancelled order closes its orders",
    "Settled gifts are never settled twice", "A void shows in the gift's history"].slice(0, statuses.length)
    .map((text, n) => ({text, status: statuses[n]}));
  const samples = {
    asks: card({say: "It asks you one question before it plans the build.", owner: "Yours to answer.", tone: "you",
      question: {text: "Which order states count as void: only Voided, or Cancelled too? The ticket says \"void\", the "
        + "parent API-100 lists both.", answer: null}, steps: steps(1, "you"), criteria: criteria("", "", "")}),
    ready: card({say: "Its plan is ready: 4 criteria. Build it starts the build.", owner: "Yours to decide.", tone: "you",
      steps: steps(2, "you"), criteria: criteria("", "", "", "")}),
    answered: card({say: "It has your answer and goes on.", owner: "Its move.", tone: "run", steps: steps(1, "run"),
      question: {text: "Which order states count as void?", answer: "Your answer: Both, Voided and Cancelled"},
      criteria: criteria("", "", "")}),
    held: card({say: "Your answer waits for your approval in its session.", owner: "Yours to approve.", tone: "you",
      steps: steps(1, "you"), question: {text: "Which order states count as void?",
        answer: "Your answer: Both, Voided and Cancelled · approve it in its session"}, criteria: criteria("", "", "")}),
    building: card({say: "It runs the repo's tests.", owner: "Its move.", tone: "run", steps: steps(3, "run"),
      repo: {name: "payments", why: "from the parent's PRs", needs: "Also needs: a PR in platform"},
      criteria: criteria("done", "done", "done", "test written")}),
    ended: card({say: "Its session ended: exited with status 1. Its branch, worktree and plan stay.",
      owner: "Yours to resume.", tone: "you", steps: steps(0, "you"), empty: "No plan yet.", term: false, stop: false}),
  };
  const row = {key: "API-191", url: "#", button: null};
  return Object.assign(part("ticketcard", {draw, frame: "ticketcard-frame", states: {
    "asks you": {c: samples.asks, r: row},
    "plan ready": {c: samples.ready, r: Object.assign({}, row, {button: {label: "Build it", act: "build", primary: true}})},
    "your answer sending": {c: samples.asks, r: row, busy: true, sent: {text: "Both, Voided and Cancelled"}},
    "your answer sent": {c: samples.answered, r: row},
    "your answer held": {c: samples.held, r: row},
    "your answer refused": {c: samples.asks, r: row, sent: {text: "Both, Voided and Cancelled",
      why: "Its session did not get your answer: the session is gone: no process of it runs"}},
    "building, a second repo": {c: samples.building, r: row},
    "its session ended": {c: samples.ended, r: row},
    "on the phone: no terminal": {c: samples.asks, r: row, local: false},
  }}), {TicketCard, samples});
})();
