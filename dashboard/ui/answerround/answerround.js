// ---------- answerround: a round of questions PR Watch's session asks on a ticket, each with its recommended answer ----------
// Under each question: each draft it names, in a fold (one.drafts, ui/draftfold/), the recommended answer, why, and Accept; "Write your own" opens the answer box (ui/answerbox/);
// below them "Accept all (N left)". An answer set shows "Accepted: …" or "Your answer: …" and, while the round is open,
// a quiet Change. Each press goes to the server (onMark, bin/tickets/answerround.py), which keeps the marks and tells the
// session once the last question has an answer: one message for the round. A ticket's card holds it (ui/ticketcard/).
// Look: mockups/accept-recommended, variant A (extra.css .mk-rec, .mk-ok, .mk-own, .mk-own-btn).
const answerRound = (() => {
  const {html, render, useState} = htmPreact;
  const HINT = "It goes with the round once every question has an answer.";
  // "Accepted: x" / "Your answer: x" from the server's words: the label, then the answer
  const said = (text, change) => {
    const at = text.indexOf(": "), accepted = text.startsWith("Accepted");
    return html`<p class="tq tdim tsaid"><span class=${accepted ? "arok" : "arown"}>${accepted ? "✓ " : ""}${text.slice(0, at + 1)}</span> ${
      text.slice(at + 2)}${change}</p>`;
  };

  // q: the card's question (bin/tickets/card.py: round, left, acceptAll, answer: set once the round went); busy: a press
  // waits; why: the reason the last press was refused; onMark([{n, accept | text | clear}]): a press, its answer {ok} (a Promise)
  function AnswerRound({q, busy = false, why = "", onMark}) {
    const [writing, write] = useState(-1);
    const open = q.answer == null;
    const save = async (n, text) => { const got = await onMark([{n, text}]); if (!got || got.ok !== false) write(-1); };   // a refused one stays open
    const box = one => html`<${answerBox.AnswerBox} key=${one.n + ":" + one.text} busy=${busy} hint=${HINT} sendLabel="Save"
      cancel=${one.recommended && html`<button class="small" onClick=${() => write(-1)}>Cancel</button>`}
      onSend=${text => save(one.n, text)}/>`;
    const recommended = one => html`<div class="arrec"><div><b>Recommended</b>${one.recommended}${one.why &&
      html`<span class="tdim">${one.why}</span>`}</div><button class="small" data-accept=${one.n} disabled=${busy}
      onClick=${() => onMark([{n: one.n, accept: true}])}>Accept</button></div><button class="linkbtn small arown-btn"
      data-write=${one.n} onClick=${() => write(one.n)}>Write your own</button>`;
    const change = one => open && html` <button class="linkbtn small" data-change=${one.n} disabled=${busy}
      onClick=${() => onMark([{n: one.n, clear: true}])}>Change</button>`;
    const item = one => html`<div class="tqone" data-n=${one.n}><p class="tq"><span class="tdim">${one.n + 1}.</span> ${one.text}</p>${
      draftFold.folds(one.drafts)}${one.said ? said(one.said, change(one)) : !one.recommended || writing === one.n ? box(one) : recommended(one)}</div>`;
    const todo = q.round.filter(one => !one.said && one.recommended && writing !== one.n).map(one => ({n: one.n, accept: true}));
    return html`<div class="around">${q.round.map(item)}${open && q.acceptAll && html`<div class="tbtns"><button
      class="small primary" data-acceptall disabled=${busy} onClick=${() => onMark(todo)}>Accept all</button><span
      class="tdim arleft">${q.left} left</span></div>`}${q.note && html`<p class="tdim">${q.note}</p>`}${why &&
      html`<p class="abwhy" role="alert">${why}</p>`}</div>`;
  }

  const draw = (el, {q, busy = false, why = "", onMark = () => {}}) =>
    render(html`<${AnswerRound} q=${q} busy=${busy} why=${why} onMark=${onMark}/>`, el);

  const item = (n, text, recommended, why, spoken = "") => ({n, text, recommended, why, said: spoken});
  const ROUND = [item(0, "How many times do we retry a failed payout batch?", "3 times, 5 minutes apart, then park it for Ops.", "Same as the refund job."),
    item(1, "Does a retry reuse the batch's idempotency key?", "Yes, so the gateway never pays a batch twice.", "The gateway rejects a repeated key."),
    item(2, "Who is told when a batch gives up?", "A message on the payout-alerts topic, no email.", "Ops already watches that topic.")];
  const asked = round => ({text: "1. … 2. … 3. …", answer: null, round, left: round.filter(one => !one.said).length,
    acceptAll: round.some(one => !one.said && one.recommended)});
  const mixed = [{...ROUND[0], said: "Accepted: " + ROUND[0].recommended},
    {...ROUND[1], said: "Your answer: Yes, but a new key after 24 hours. The gateway forgets older keys."}, ROUND[2]];
  const all = mixed.map(one => ({...one, said: one.said || "Accepted: " + one.recommended}));
  return Object.assign(part("answerround", {kind: "card", note: "A round of questions, each with its answer.", draw, frame: "answerround-frame", states: {
    "a round arrives": {q: asked(ROUND)},
    "one accepted, one written": {q: asked(mixed)},
    "all answered": {q: {...asked(all), answer: "Your answer: …", note: "Approve your answers in its session."}},
    "one has no recommended answer": {q: asked([ROUND[0], item(1, "Keep the old column?", "", "")])},
    "a press refused": {q: asked(ROUND), why: "Its session did not get your answer: the session is gone"},
  }}), {AnswerRound});
})();
