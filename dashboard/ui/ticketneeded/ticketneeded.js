// ---------- ticketneeded: a ticket's session says a ticket is needed (bin/newticket/needed.py) ----------
// Under the row of its story on My tickets, open or not: "A ticket is needed" in amber with its age at the right, the
// what in bold, "Why: …" and where it comes from, then Open a ticket… (the New ticket chat drafts at once), Chat about it
// (it talks first, drafts when you say) and Not needed, a plain text button. Once a chat has it, or the ticket is made:
// a green dot and one line, "open the chat" while the chat runs, "hide" once the ticket is made. The look: mockups/new-ticket (panel 1). The words are
// the server's (GET /api/newticket/needed). Not in the page: it loads with My tickets (dashboard/pages.py).
const ticketNeeded = (() => {
  const {html, render, useState} = htmPreact;
  const HINT = "Open a ticket: the chat drafts at once. Chat about it: it talks first and drafts when you say. The ticket's session goes on with its own work.";

  const age = at => {                                   // "4 min", "2 h", "3 d"; Questions for others' too
    const min = Math.max(0, Math.round((Date.now() - Date.parse(at)) / 6e4));
    return min < 1 ? "just now" : min < 60 ? `${min} min` : min < 1440 ? `${Math.round(min / 60)} h` : `${Math.round(min / 1440)} d`;
  };

  // ask: one of the server's asks {id, key, what, why, at, state, say, from, again, line}; onOpen(how): "open" or "chat";
  // onDismiss(): Not needed; onShow(): open the chat it started
  function Needed({ask, onOpen = () => {}, onDismiss = () => {}, onShow = () => {}}) {
    const [busy, setBusy] = useState(false);
    const go = how => async () => { setBusy(true); try { await onOpen(how); } finally { setBusy(false); } };
    if (ask.state !== "open") return html`<div class="tkneed" data-ask=${ask.id}><div class="tkndone"><span class="ok">●</span><span>${ask.line}${
      ask.state === "chat" ? html` <button class="tknlink" onClick=${onShow}>open the chat</button>`
        : html` <button class="tknlink" onClick=${onDismiss}>hide</button>`}</span></div></div>`;
    return html`<div class="tkneed" data-ask=${ask.id}>
      <div class="tknh"><span class="tknk">${ask.say}${ask.again && html` <span class="tknage">· ${ask.again}</span>`}</span><span class="tknage">${age(ask.at)}</span></div>
      <div class="tknt">${ask.what}</div>
      <div class="tknwhy">Why: ${ask.why}</div>
      <div class="tknwhy">${ask.from}</div>
      <div class="tknacts"><button class="small primary" disabled=${busy} onClick=${go("open")}>Open a ticket…</button>
        <button class="small" disabled=${busy} onClick=${go("chat")}>Chat about it</button>
        <button class="small tknghost" disabled=${busy} onClick=${onDismiss}>Not needed</button></div>
      <div class="tknhint">${HINT}</div>
    </div>`;
  }

  // {row key: [the asks that show under it]}: under its story's row, else its own ticket's, else "" (the top, under the title)
  function placed(asks, groups) {
    const keys = new Set(groups.flatMap(g => g.rows).flatMap(function walk(r) { return [r.key, ...(r.subtasks || []).flatMap(walk)]; }));
    const found = {};
    for (const ask of asks) (found[keys.has(ask.story) ? ask.story : keys.has(ask.key) ? ask.key : ""] ||= []).push(ask);
    return found;
  }

  const draw = (el, props) => render(html`<${Needed} ...${props}/>`, el);
  const ago = min => new Date(Date.now() - min * 6e4).toISOString();   // the gallery's times
  const sample = (more = {}) => ({ask: Object.assign({id: "ab12cd34", key: "API-204", story: "API-204", what: "Close the payment check when an order is voided",
    why: "agreed with the payments team today; it is outside this story's criteria, so this PR leaves it.", at: ago(4), count: 1, state: "open",
    say: "A ticket is needed", from: "From: API-204's session and its notes."}, more)});
  return Object.assign(part("ticketneeded", {kind: "card", note: "A ticket is needed.", draw, frame: "ticketneeded-frame", states: {
    "asks": sample(),
    "asked again": sample({count: 2, again: "asked again"}),
    "chat started": sample({state: "chat", line: "New ticket chat started · drafting from API-204's ask"}),
    "created": sample({state: "created", created: "API-221", told: true, line: "API-221 created · API-204's session told the key"}),
    "created, no session runs": sample({state: "created", created: "API-221", told: false,
      line: "API-221 created · API-204's session is told when a session of API-204 runs"}),
  }}), {Needed, placed, sample, age});
})();
