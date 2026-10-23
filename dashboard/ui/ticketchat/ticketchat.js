// ---------- ticketchat: the Ticket chat in a ticket's group on My PRs (bin/ticketchat/) ----------
// Each ticket group has a "Chat" row under its title line (ui/ticketgroups/ puts <div class="tgchat" data-chat="KEY">; mount()
// fills it). The chat is the chat part (ui/chat/) with the Ticket spec: it borrows the ticket's own PR Watch session, so it
// has no End chat and no Stop; with no session running the box says "No session runs for this ticket" and Send is off.
// Closed, the row says what waits for you first (amber: a question, the plan, a ticket needed), else the last thing said;
// a ticket with no chat and no session stays empty. A card's buttons act: Build it (POST /api/tickets/build), Open a
// ticket… and Chat about it (POST /api/newticket/needed/open, then My tickets), Not needed (…/dismiss); a refusal shows
// under the chat. The lines are read from GET /api/ticketchat, at most every 30 s. One element per key is kept and moved
// into each new placeholder, so an open chat keeps its state (hold() and place() also keep its cursor and scroll) when My PRs draws again. Loads with My tickets (pages.py).
const ticketChat = (() => {
  const {html, render, useState} = htmPreact;
  const WHERE = "/api/ticketchat", SPEC = "Ticket", AGAIN = 30e3, OFF = "No session runs for this ticket";
  const ASK = "Ask its session";                        // the closed row's line while nothing was said
  const kept = new Map();                               // key → its element, moved into the placeholder of each draw
  let known = {}, readAt = 0, readFor = "", reading = false;   // the lines read, when, for which keys

  const off = chat => chat && chat.state !== "started" ? OFF : "";

  // name: the ticket's key; info: GET /api/ticketchat's entry of it ({id, on, line, waits}, {} for none); running: its session
  // runs (the group says); chatProps: the chat's, for a test or the gallery; startOpen: shown open
  function Panel({name, info = {}, running = false, chatProps = {}, startOpen = false, call = (path, body) => api.post(path, body), onFold = () => {}}) {
    const [open, setOpen] = useState(startOpen), [note, setNote] = useState("");
    const fold = () => { setOpen(!open); onFold(); };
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
    return html`<div class=${"tgchat-in" + (open ? " open" : "")}>
      <button class="tgchat-row" aria-expanded=${open} onClick=${fold}><span class="tgchat-k">Chat</span>
        <span class=${"tgchat-line" + (!open && info.waits ? " waits" : "")}>${open ? "Hide" : info.line || ASK}</span>
        <span class="tgchat-go" aria-hidden="true">${open ? "⌄" : "›"}</span></button>
      ${open ? html`<${chatPart.Chat} ...${given} title=${"Chat · " + name} off=${off} onCard=${press} ...${chatProps}/>` : ""}
      ${note ? html`<p class="tgchat-note" role="alert">${note}</p>` : ""}</div>`;
  }

  const shown = (key, running) => known[key] || running;

  // My PRs sets its html over the chats: what an open chat had (the cursor in its box, how far its thread is scrolled)
  // is kept before (hold()) and given back after (place()), as the page's own focus keeping does for its controls
  const held = new Map();
  function hold() {
    held.clear();
    for (const [key, el] of kept) {
      const box = el.querySelector("textarea"), list = el.querySelector(".cht-list");
      if (list) held.set(key, {scroll: list.scrollTop, focus: box && box === document.activeElement ? [box.selectionStart, box.selectionEnd] : null});
    }
  }
  function restore(key, el) {
    const was = held.get(key), box = el.querySelector("textarea"), list = el.querySelector(".cht-list");
    held.delete(key);
    if (!was) return;
    if (list) list.scrollTop = was.scroll;
    if (box && was.focus) { box.focus(); box.setSelectionRange(...was.focus); }
  }

  function place(hosts) {                               // each placeholder gets its key's element, or stays empty
    for (const host of hosts) {
      const key = host.dataset.chat, running = host.dataset.running === "1";
      if (!shown(key, running)) { host.replaceChildren(); continue; }
      let el = kept.get(key);
      if (!el) kept.set(key, el = document.createElement("div"));
      render(html`<${Panel} name=${key} info=${known[key] || {}} running=${running} onFold=${() => { readAt = 0; }}/>`, el);
      if (el.parentNode !== host) { host.replaceChildren(el); restore(key, el); }
    }
  }

  function read(keys) {                                 // the closed rows' lines, kept
    const asked = keys.join(",");
    if (reading || !asked || (asked === readFor && Date.now() - readAt < AGAIN)) return Promise.resolve(false);
    reading = true; readFor = asked; readAt = Date.now();
    return api.get(WHERE, {keys: asked}).then(got => {
      if (!got || !got.chats) return false;
      const same = JSON.stringify(got.chats) === JSON.stringify(known); known = got.chats; return !same;
    }).catch(() => { readAt = 0; return false; }).finally(() => { reading = false; });
  }

  // root: the page's part holding the groups; called after each draw of My PRs. The read's answer places the groups the page has then.
  let page = null;
  const hostsOf = root => [...root.querySelectorAll(".tgchat[data-chat]")];
  function mount(root) {
    page = root;
    const hosts = hostsOf(root);
    place(hosts);
    read(hosts.map(host => host.dataset.chat)).then(changed => { if (changed) place(hostsOf(page)); }).catch(() => {});
  }

  // the gallery: the closed row waiting for you, an open chat with a plan card, a ticket whose session is gone
  const at = hm => `2026-10-21T${hm}:00Z`;
  const msg = (n, hm, who, kind, text, fields = {}) => ({n, at: at(hm), who, kind, text, fields});
  const record = (state, extra = {}) => ({id: "ab12cd34", spec: SPEC, state, hold: state === "held" ? "nosession" : "", view: "", borrowed: true,
    buttons: {plan: ["Build it"], "ticket-needed": ["Open a ticket…", "Chat about it", "Not needed"]}, ...extra});
  const QUESTION = "Which states count as void: only Voided, or Cancelled too?";
  const open = (chat, messages) => ({name: "API-7", startOpen: true, info: {id: chat.id, on: chat.state === "started", line: "", waits: false}, running: chat.state === "started",
    chatProps: {data: {chat, messages, live: null, noAnswer: false}, poll: 0, read: async () => ({ok: false})}});
  const draw = (el, props) => render(html`<${Panel} ...${props}/>`, el);
  return Object.assign(part("ticketchat", {draw, frame: "ticketchat-frame", states: {
    "closed, waiting for you": {name: "API-7", info: {id: "ab12cd34", on: true, line: QUESTION, waits: true}, running: true},
    "open, with a plan": open(record("started"), [
      msg(1, "09:10", "you", "say", "How will it treat a cancelled order?"),
      msg(2, "09:11", "session", "say", "It counts as void: the ticket's second criterion says so."),
      msg(3, "09:14", "session", "plan", "Repo: api\n- [planned] A voided market closes its payment check\n- [planned] A cancelled one too", {label: "The plan · API-7", key: "API-7"})]),
    "no session": open(record("held"), [msg(1, "09:20", "app", "status", "No session runs for this ticket.")]),
  }}), {mount, hold, Panel});
})();
