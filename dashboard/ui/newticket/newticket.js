// ---------- newticket: New ticket, a chat on My tickets that drafts a Jira ticket (bin/newticket/) ----------
// The button "New ticket" at the right of My tickets' title opens the chat part (ui/chat/) with New ticket's spec in the
// side column (ui/ticketside/); on a phone (≤430 px) as a full-height sheet. Its × (the chat's head) or End chat session
// closes it; the button again hides it. Its session drafts with
// the app's tools; its draft shows as one row (ui/draftview/) in the chat's slot above the box, and "Open ›" shows it beside the chat,
// where the list was. Nothing is written to Jira before the press of Create it. The look: mockups/ticket-popup. Not in the page: it loads with My tickets (dashboard/pages.py).
const newTicket = (() => {
  const {html, render, useState, useEffect} = htmPreact;
  const CHAT = "/api/chat", SPEC = "New ticket";

  const Button = ({on, onClick}) => html`<button class="small primary tknew" aria-pressed=${on ? "true" : "false"} onClick=${onClick}>New ticket</button>`;

  // The panel in My tickets' side column: the chat, the draft's row in its slot, and the draft's view beside it once "Open ›" is pressed.
  // onClose: the chat's ×; id: a chat open already; about: the key of the ticket whose session asked for it (the title says so); chatProps (the chat's) and preview (the draft's) for a test or the gallery
  function Panel({id: given, about = "", onClose = () => {}, chatProps = {}, preview = {}}) {
    const [id, setId] = useState(given || (chatProps.data && chatProps.data.chat.id)), [open, setOpen] = useState(false);
    const d = draftView.useDraft({chat: id, ...preview}), created = !!(d.said && d.said.ok);
    useEffect(() => {
      if (id) return;
      api.post(CHAT + "/open", {spec: SPEC, args: {}}).then(found => { if (found.ok) setId(found.chat.id); }).catch(() => {});
    }, []);
    useEffect(() => {
      const close = () => setOpen(false);
      draftView.show(open && d.shown && !created ? {d, onClose: close} : null);
    });
    useEffect(() => () => draftView.show(null), []);
    const slot = id && ((d.shown && d.shown.ready) || d.said) ? html`<${draftView.Row} d=${d} onOpen=${() => setOpen(true)}/>` : null;
    return html`<div class="tkpanel">
      ${id ? html`<${chatPart.Chat} id=${id} title=${about ? `New ticket · about ${about}` : "New ticket"} letter="P" slot=${slot} cardsOff=${true} onClose=${onClose} onEnded=${onClose} ...${chatProps}/>` : html`<p class="tkwait">Opening the chat…</p>`}</div>`;
  }

  const draw = (el, props) => render(props.panel ? html`<${Panel} ...${props.panel}/>` : html`<${Button} ...${props}/>`, el);

  // the gallery: the button, the chat with a draft card, the row under it
  const at = n => `2026-10-20T01:5${n}:00Z`;
  const msg = (n, who, kind, text, fields = {}) => ({n, at: at(n), who, kind, text, fields});
  const chat = {id: "ab12cd34", spec: SPEC, state: "started", hold: "", view: "ticket-draft", buttons: {draft: ["Create in Jira…"]}};
  const thread = [
    msg(1, "you", "say", "We agreed the void should close the payment check. Make a ticket for it."),
    msg(2, "session", "say", "Read the thread, SHOP-4664 and its 3 subtasks, and 2 open PRs.\n\n**Looks close:** SHOP-4512 (Done). Different: cancel, not void.",
      {sources: [{label: "SHOP-4664", link: "https://example.test/browse/SHOP-4664"}]}),
    msg(3, "session", "changed", "Changed: type Task → Story · sprint → Sprint 42", {undo: "1"}),
    msg(4, "session", "draft", "", {label: "Draft 2 · Task · \"Close the payment check when an order is voided\" · 6 criteria"}),
  ];
  const panel = (preview = {}) => ({panel: {chatProps: {data: {chat, messages: thread, live: null, noAnswer: false}, poll: 0,
    read: async () => ({ok: false})}, preview: {poll: 0, ...preview}}});
  return Object.assign(part("newticket", {kind: "dialog", note: "A chat that drafts a Jira ticket.", draw, frame: "newticket-frame", states: {
    "closed": {on: false},
    "open, with a draft": panel(),
    "the row": panel({first: draftView.samples.create}),
  }}), {Button, Panel});
})();
