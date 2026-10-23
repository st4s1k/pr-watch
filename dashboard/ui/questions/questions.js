// ---------- questions: Questions for others, at the top of My tickets (bin/tickets/questions.py) ----------
// What a ticket's session needs someone else to decide. "Questions for others 2" and its note, then a row per question:
// a chevron, the key, its kind ("Blocks the build" amber, "Built as the ticket says" grey), the question, who decides,
// its age. Opened: its parts (Case, each Rule with its link, Today, the Choices one per line, the Pick, what it
// Blocks) and what was searched first; Copy and Copy for Jira (rich text and plain beside it, "Copied" for 2 s); then
// "Their answer": the answer box (ui/answerbox/) with "Link to where it was decided" inside it, needed before Send;
// after Send, what the session read: "Decided: … · <link> · Answer again". Under the list, "Add a decision": a story's
// key and the same box, for an agreement that answers no question (a thread pasted as it is), kept with its link as
// the story's decision, which its PRs' reviews read (bin/tickets/decisions.py). The words are the server's. Not in the
// page: it loads with My tickets (dashboard/pages.py). Look: mockups/decisions-needed, "Copy" for its "Copy for
// Slack" (2026-10-20: no chat tool named).
const questionsUi = (() => {
  const {html, render, useState} = htmPreact;
  const NOTE = "Copy each to who decides. Only one that blocks stops its ticket; the rest go on as the ticket says.";
  const KIND = {blocks: "Blocks the build", built: "Built as the ticket says"};
  const HINT = "Write it, or paste the thread as it is. The link is needed: a decision is cited by its link, never a name alone. Return adds a line; ⌘Return sends.";
  const NO_LINK = "Add the link to where it was decided: a decision is cited by its link";   // questions.py's NO_LINK
  const LINK = /^https?:\/\/\S+$/;
  const host = link => { try { return new URL(link).host; } catch (e) { return link; } };

  const copy = (both, done) => {                        // {html, plain} to the clipboard as both kinds, else plain text
    const plain = () => navigator.clipboard.writeText(both.plain);
    const rich = window.ClipboardItem ? navigator.clipboard.write([new ClipboardItem({
      "text/html": new Blob([both.html], {type: "text/html"}), "text/plain": new Blob([both.plain], {type: "text/plain"})})]) : plain();
    rich.catch(plain).then(done, () => {});
  };

  const Parts = ({q}) => {                                 // the question's parts as label and value rows
    const p = q.parts;
    const choices = [...p.choices, "Something else"].map((c, n) => html`<div>${"abcdefghijklmnopqrstuvwxyz"[n]}) ${c}</div>`);
    return html`<div class="qparts">
      <div class="qpart"><b>Why</b><span>${p.why}</span></div>
      <div class="qpart"><b>Case</b><span>${p.case}</span></div>
      ${p.rules.map((r, n) => html`<div class="qpart"><b>Rule ${n + 1}</b><span><a href=${r.link} target="_blank" rel="noopener">${r.name}</a>: ${r.says}</span></div>`)}
      <div class="qpart"><b>Today</b><span>${p.today}</span></div>
      <div class="qpart"><b>Choices</b><span>${choices}</span></div>
      <div class="qpart"><b>Pick</b><span>${p.pick}, ${p.pickWhy}</span></div>
      <div class="qpart"><b>Blocks</b><span>${q.blocks || "Nothing: built as the ticket says."}</span></div>
      <div class="qsearch">Searched first: ${p.checked}</div>
    </div>`;
  };

  // q: one of the server's questions; onSend(text, link): the press, its answer {ok, message}
  const Opened = ({q, onSend, refused = ""}) => {
    const [copied, setCopied] = useState(""), [link, setLink] = useState(""), [why, setWhy] = useState(refused);
    const [busy, setBusy] = useState(false), [again, setAgain] = useState(!q.answer);
    const copyAs = which => () => copy(q.copies[which], () => { setCopied(which); setTimeout(() => setCopied(""), 2000); });
    const send = async text => {
      if (!LINK.test(link.trim())) return setWhy(NO_LINK);
      setBusy(true); setWhy("");
      const got = await onSend(text, link.trim());
      setBusy(false);
      if (got && got.ok) setAgain(false); else setWhy((got && got.message) || "refused");
    };
    return html`<div class="qcard">
      <div class="qlbl">Question</div>
      <${Parts} q=${q}/>
      <div class="qacts"><button class="small primary" onClick=${copyAs("text")}>${copied === "text" ? "Copied" : "Copy"}</button>
        <button class="small" onClick=${copyAs("jira")}>${copied === "jira" ? "Copied" : "Copy for Jira"}</button>
        <span class="qhint">Copy: the short form. Jira: all of the above.</span></div>
      ${again ? html`<div class="qlbl">Their answer</div>
        <${answerBox.AnswerBox} text=${(q.answer && q.answer.text) || ""} why=${why} busy=${busy} hint=${HINT} sendLabel="Send to the session"
          onSend=${send}>
          <${LinkField} link=${link} setLink=${setLink}/><//>`
        : html`<div class="qlbl">What the session read</div>
        <div class="qread"><b>Decided:</b> ${q.read ? q.read.said : "sent; the session reads it"}
          <a href=${q.answer.link} target="_blank" rel="noopener">${host(q.answer.link)}</a>
          <button class="qagain" onClick=${() => setAgain(true)}>Not right? Answer again</button></div>`}
    </div>`;
  };

  // the link's field inside the answer box: needed before Send
  const LinkField = ({link, setLink}) => html`<label class="qlink"><span>Link to where it was decided</span><input type="url"
    value=${link} placeholder="https://…" onInput=${event => setLink(event.currentTarget.value)}/></label>`;

  // Add a decision: a story's key, the agreement and its link; onDecide(key, text, link): the press, its answer
  const AddDecision = ({onDecide, story = "", adding = false}) => {
    const [open, setOpen] = useState(adding), [key, setKey] = useState(story), [link, setLink] = useState("");
    const [why, setWhy] = useState(""), [busy, setBusy] = useState(false), [kept, setKept] = useState("");
    if (!open) return html`<div class="qadd"><button class="qagain" onClick=${() => setOpen(true)}>Add a decision</button>${
      kept && html`<span class="qhint">${kept}</span>`}</div>`;
    const send = async text => {
      if (!/^[A-Z][A-Z0-9]*-\d+$/.test(key.trim())) return setWhy("Name the story it is for, such as API-12");
      if (!LINK.test(link.trim())) return setWhy(NO_LINK);
      setBusy(true); setWhy("");
      const got = await onDecide(key.trim(), text, link.trim());
      setBusy(false);
      if (got && got.ok) { setOpen(false); setKept(`Kept on ${key.trim()}: its PRs' reviews read it.`); }
      else setWhy((got && got.message) || "refused");
    };
    const close = () => { setOpen(false); setWhy(""); setLink(""); setKey(story); };   // nothing kept: what was typed is dropped
    return html`<div class="qcard qadding" onKeyDown=${event => event.key === "Escape" && close()}>
      <div class="qlbl">A decision made outside Jira (a Slack thread, a call): the story's PR reviews read it.</div>
      <label class="qkeyfield"><span>Story</span><input value=${key} placeholder="API-12" onInput=${event => setKey(event.currentTarget.value)}/></label>
      <${answerBox.AnswerBox} why=${why} busy=${busy} hint=${HINT} sendLabel="Keep the decision" onSend=${send}
        cancel=${html`<button class="qcancel" onClick=${close}>Cancel</button>`}>
        <${LinkField} link=${link} setLink=${setLink}/><//>
    </div>`;
  };

  // questions: GET /api/tickets' "questions"; onSend(q, text, link): POST /api/tickets/question, its answer; onDecide(key,
  // text, link): POST /api/tickets/decision; open: the "<key>/<id>" shown opened at first; refused: a why the opened
  // ones show at first, and adding Add a decision opened (the gallery's). With no question: only Add a decision.
  function List({questions, onSend = async () => ({ok: true}), onDecide = async () => ({ok: true}), open: first = [], refused = "",
    adding = false}) {
    const [open, setOpen] = useState(() => new Set(first));
    const flip = id => setOpen(was => { const now = new Set(was); now.has(id) ? now.delete(id) : now.add(id); return now; });
    if (!questions.length) return html`<div class="qband qnone"><${AddDecision} onDecide=${onDecide} adding=${adding}/></div>`;
    return html`<div class="qband">
      <div class="qhead">Questions for others <span class="n">${questions.filter(q => !q.answer).length || ""}</span><span class="qnote">${NOTE}</span></div>
      ${questions.map(q => { const id = q.key + "/" + q.id, shown = open.has(id); return html`
        <div class=${"qrow" + (shown ? " open" : "")} role="button" tabindex="0" aria-expanded=${shown} onClick=${() => flip(id)}
          onKeyDown=${event => (event.key === "Enter" || event.key === " ") && (event.preventDefault(), flip(id))}>
          <span class=${caretUi.cls(shown)} aria-hidden="true"></span><span class="qkey">${q.key}</span>
          <span class=${"qkind" + (q.kind === "blocks" ? "" : " grey")}>${KIND[q.kind]}</span>
          <span class="qtitle" title=${q.title}>${q.title}</span><span class="qwho">${q.role}</span>
          <span class="qage">${ticketNeeded.age(q.at)}</span></div>
        ${shown && html`<${Opened} key=${id + (q.answer ? q.answer.at : "")} q=${q} refused=${refused}
          onSend=${(text, link) => onSend(q, text, link)}/>`}`; })}
      <${AddDecision} onDecide=${onDecide} story=${questions[0].key} adding=${adding}/>
    </div>`;
  }

  const draw = (el, props) => render(html`<${List} ...${props}/>`, el);
  const ago = min => new Date(Date.now() - min * 6e4).toISOString().replace(/\.\d+Z$/, "Z");   // the gallery's times
  const parts = {title: "A booking cancelled after check-in: refund the price, or keep the fee?",
    why: "The two rules say opposite things after check-in.",
    case: "Booking 4471, price 10.00, fee 5.00, checked in. The guest cancels an hour later.",
    rules: [{name: "ADR-012 · Cancels", link: "https://example.org/adr/012", says: "a cancel refunds the price."},
      {name: "ADR-019 · Checked-in stays", link: "https://example.org/adr/019", says: "a checked-in stay is never changed."}],
    today: "The code refunds the price and keeps the fee: the customer gets 10.00.",
    choices: ["Refund the price and the fee.", "Keep the booking and refund nothing."],
    pick: "a", pickWhy: "a cancel undoes the booking.", checked: "API-140's notes and Jira comments, the cancels thread of 2 Oct. Not answered there."};
  const copies = {text: {html: "", plain: ""}, jira: {html: "", plain: ""}};
  const blocks = {key: "API-191", id: "q1", kind: "blocks", title: parts.title, role: "Architect", at: ago(12),
    blocks: "AC 3, the cancel after check-in. AC 1 and 2 are built.", parts, copies, answer: null, read: null};
  const built = {key: "API-204", id: "q1", kind: "built", title: "The ticket says 30 s timeout; ADR-008 says 10 s. Which one?",
    role: "Architect", at: ago(60), blocks: "", parts: Object.assign({}, parts, {title: "The ticket says 30 s timeout; ADR-008 says 10 s. Which one?"}),
    copies, answer: null, read: null};
  const answered = Object.assign({}, blocks, {answer: {text: "(a). ADR-019 is about returns.", link: "https://example.org/thread/1", at: ago(5)},
    read: {said: "refund the price and the fee; ADR-019 does not cover cancels.", at: ago(4)}});
  return Object.assign(part("questions", {draw, frame: "questions-frame", states: {
    "blocks, open": {questions: [blocks, built], open: ["API-191/q1"]},
    "built as the ticket says": {questions: [built], open: ["API-204/q1"]},
    "answered, what the session read": {questions: [answered, built], open: ["API-191/q1"]},
    "refused: no link": {questions: [blocks], open: ["API-191/q1"], refused: NO_LINK},
    "no question: Add a decision": {questions: []},
    "Add a decision, opened": {questions: [], adding: true},
  }}), {List});
})();
