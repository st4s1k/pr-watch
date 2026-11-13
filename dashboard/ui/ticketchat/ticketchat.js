// ---------- ticketchat: the Ticket chat of a ticket, opened beside its card (bin/ticketchat/) ----------
// A card's bar has a Chat button (ui/minecard/ and ui/groupcard/ put `<button class="cbchat" data-chatkey="KEY">`; mount()
// fills it): it opens the chat in the side pane (ui/sidechat/), and a blue dot says the session wrote since you last looked.
// The chat is the chat part (ui/chat/) with the Ticket spec: it has its own session, which your message starts (opening
// starts nothing), and again after 30 idle minutes. The box is on until the chat ends. A ticket with no chat and no session
// has no button on a card's bar; the opened My tickets row's Chat (ui/ticketside/) shows for every ticket. A card's buttons act: Build it (POST /api/tickets/build), Open a ticket… and Chat about
// it (POST /api/newticket/needed/open, then My tickets), Not needed (…/dismiss); a refusal shows under the chat. What the
// buttons show is read from GET /api/ticketchat, at most every 30 s. Loads with My tickets (pages.py).
const ticketChat = (() => {
  const {html, render, useState} = htmPreact;
  const WHERE = "/api/ticketchat", SPEC = "Ticket", AGAIN = 30e3, MOVING = "Its session starts in the new repo";
  let known = {}, readAt = 0, readFor = "", reading = false;   // the lines read, when, for which keys

  const off = chat => chat && chat.hold === "moving" ? MOVING : "";

  // name: the ticket's key; info: GET /api/ticketchat's entry of it ({id, on, line, waits, unread}, {} for none); chatProps: the chat's, for a test or the gallery; onClose: the pane's ×
  function Pane({name, info = {}, chatProps = {}, onClose = null, quote = null, onUnquote = () => {}, call = (path, body) => api.post(path, body)}) {
    const [note, setNote] = useState("");
    const press = async (message, label) => {          // a button of a card of the chat
      const key = message.fields.key || name;
      const body = {"Build it": ["/api/tickets/build", {key: message.fields.build || key}], "Not needed": ["/api/newticket/needed/dismiss", {id: message.fields.id}],
        "Open a ticket…": ["/api/newticket/needed/open", {id: message.fields.id, how: "open"}],
        "Chat about it": ["/api/newticket/needed/open", {id: message.fields.id, how: "chat"}]}[label];
      if (!body) return;
      const answer = await call(...body);
      setNote(answer && answer.ok === false && answer.message ? answer.message : "");
      if (answer && answer.ok !== false && body[0].endsWith("/open")) location.hash = ticketTab.HASH;
    };
    const given = info.id ? {id: info.id} : {open: {spec: SPEC, args: {key: name}}};
    return html`<${chatPart.Chat} ...${given} title=${"Chat · " + name} off=${off} onCard=${press} onClose=${onClose} quote=${quote} onUnquote=${onUnquote} ...${chatProps}/>
      ${note ? html`<p class="cbchat-note" role="alert">${note}</p>` : ""}`;
  }

  // the pane for a ticket (ui/sidechat/): opening it clears the dot at the next read
  function pane(key, onClose, quote, onUnquote) {
    readAt = 0;
    return html`<${Pane} key=${key} name=${key} info=${known[key] || {}} onClose=${onClose} quote=${quote} onUnquote=${onUnquote}/>`;
  }

  const shown = (key, running) => known[key] || running;
  const inside = () => `${ICON.reply}<span class="cbchat-w">Chat</span><i class="cbchat-dot" aria-hidden="true"></i>`;

  function fill(button) {                               // the bar's Chat button: shown when the ticket has a chat or a session
    const key = button.dataset.chatkey, unread = !!(known[key] || {}).unread;
    if (!button.firstChild) button.innerHTML = inside();
    button.hidden = !shown(key, button.dataset.running === "1");
    button.classList.toggle("unread", unread);
    button.setAttribute("aria-label", unread ? "Chat, new messages" : "Chat");
    button.title = "Chat";
    button.setAttribute("aria-pressed", String(sideChat.openKey() === key));
    button.onclick = () => sideChat.toggle(key, button);
  }

  function read(keys) {                                 // the buttons' state, kept
    const asked = keys.join(",");
    if (reading || !asked || (asked === readFor && Date.now() - readAt < AGAIN)) return Promise.resolve(false);
    reading = true; readFor = asked; readAt = Date.now();
    return api.get(WHERE, {keys: asked}).then(got => {
      if (!got || !got.chats) return false;
      const same = JSON.stringify(got.chats) === JSON.stringify(known); known = got.chats; return !same;
    }).catch(() => { readAt = 0; return false; }).finally(() => { reading = false; });
  }

  // root: the page's part holding the cards; called after each draw of My PRs. The read's answer fills the buttons the page has then.
  let page = null;
  const buttonsOf = root => [...root.querySelectorAll(".cbchat[data-chatkey]")];
  function mount(root) {
    page = root;
    const buttons = buttonsOf(root);
    buttons.forEach(fill);
    read([...new Set(buttons.map(button => button.dataset.chatkey))]).then(changed => { if (changed) buttonsOf(page).forEach(fill); }).catch(() => {});
    if (typeof askRow !== "undefined") askRow.mark(root);   // a redraw keeps the asked row's edge
  }
  const refresh = () => { readAt = 0; if (page) mount(page); };   // the buttons are read again now

  // the gallery: an open chat with a plan card, a chat whose session ended
  const at = hm => `2026-10-21T${hm}:00Z`;
  const msg = (n, hm, who, kind, text, fields = {}) => ({n, at: at(hm), who, kind, text, fields});
  const record = (state, extra = {}) => ({id: "ab12cd34", spec: SPEC, state, hold: "", view: "", settles: ["status", "pr-ready"],
    buttons: {plan: ["Build it"], "ticket-needed": ["Open a ticket…", "Chat about it", "Not needed"]}, ...extra});
  const open = (chat, messages) => ({name: "API-7", info: {id: chat.id, on: chat.state === "started", line: "", waits: false},
    chatProps: {data: {chat, messages, live: null, noAnswer: false}, poll: 0, read: async () => ({ok: false})}});
  const PLAN = [msg(1, "09:10", "you", "say", "How will it treat a cancelled order?"),
    msg(2, "09:11", "session", "say", "It counts as void: the ticket's second criterion says so."),
    msg(3, "09:14", "session", "plan", "Repo: api\n- [planned] A voided market closes its payment check\n- [planned] A cancelled one too", {label: "The plan · API-7", key: "API-7"})];
  const draw = (el, props) => render(html`<${Pane} ...${props}/>`, el);
  return Object.assign(part("ticketchat", {kind: "card", note: "The Ticket chat.", draw, frame: "ticketchat-frame", states: {
    "open, with a plan": open(record("started"), PLAN),
    "asked about a row": Object.assign(open(record("started"), PLAN),
      {quote: {id: "x", head: "AC 2 · retry.py:48", words: "A voided market closes its payment check, and a cancelled one too, in the same way."}}),
    "stopped": open(record("stopped"), [msg(1, "09:20", "app", "status", "Its session ended after 30 idle minutes. Your next message starts it again.")]),
  }}), {mount, pane, refresh, Pane});
})();
