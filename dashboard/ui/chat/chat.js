// ---------- chat: one chat part every use drives by its spec (bin/chat/) ----------
// The thread (ui/chat/chatmessage.js), a slot above the box for the use's own view, the box (chatbox.js). Everything
// happens in the thread: a status is a line in it, never a bar beside it. It reads GET /api/chat every few seconds (the
// whole thread: a thread is short) and posts what you type. A use gives: id (a chat opened already) or open ({spec,
// args}: the chat opens, its session starts); title and letter of the session; slot: a vnode for the use's view;
// onCard(message, label): a press on a button of its own cards; off: why the box is off, text or chat => text ("" for
// on: Send and the field are disabled, the text its placeholder); a borrowed chat (its session is the ticket's) has no End chat and no Stop; onTerm(id): Open terminal (the Mac only); read(id), send(id, body) and
// call(path, body) for a test or the gallery (default: api); data: a thread to show as it is, {chat, messages, live, busy, now,
// nowSince, noAnswer, seen}, with poll 0. "New" divides what came since you last looked; "↓ new" takes you to the bottom. What you
// have seen is kept in the chat's folder (POST /api/chat/seen, once the bottom is in view), so a reload, the phone and
// the ticket's Chat button (ui/ticketchat/) know it. onClose: a × at the head's right closes the pane the chat is in. onEnded: told after End chat was answered ok, so the page can drop the pane. quote ({head, words}) and onUnquote: a row quoted above the box (Ask ›, ui/askrow/); a send carries it and drops it.
// Phone: the same thread, the box at the bottom. The look: mockups/chat-part2.
const chatPart = (() => {
  const {html, render, useState, useRef, useEffect, useLayoutEffect, useCallback} = htmPreact;
  const POLL = 3000;                                    // ms between reads
  const NEAR = 80;                                      // px from the bottom that still counts as at the bottom
  const WHERE = "/api/chat";
  const ONLINE = /^(127\.0\.0\.1|localhost)$/.test(location.hostname);   // the page on the Mac itself: Open terminal needs it
  const last = list => list.length ? list[list.length - 1].n : 0;

  function Chat({id, open, title = "Chat", letter = "S", slot = null, cardsOff = false, onCard = () => {}, off = "", data,
                 onClose = null, onEnded = null, onTerm = typeof openTerminal === "function" ? chat => openTerminal({dataset: {term: "chat#0", ticket: "chat:" + chat, title: "The chat's session"}, textContent: "Open terminal"}) : null,
                 poll = POLL, read = id => api.get(WHERE, {id}), send = (id, body) => api.post(WHERE + "/send", {id, ...body}),
                 call = (path, body) => api.post(WHERE + path, body), quote = null, onUnquote = () => {}}) {
    const [chatId, setChatId] = useState(id || (data && data.chat.id));
    const [state, setState] = useState(data || {chat: null, messages: [], live: null, noAnswer: false});
    const [seen, setSeen] = useState(data && data.seen != null ? data.seen : null);
    const [since, setSince] = useState(null);             // what the server said you had seen when the chat opened: the "New" stays until you send
    const [menu, setMenu] = useState(null), picked = useRef("");   // the right-click menu (chatmenu.js) and the words selected when the button went down
    const [busy, setBusy] = useState(false), [away, setAway] = useState(false), [note, setNote] = useState("");
    const list = useRef(null), boxRef = useRef(null), atEnd = useRef(true), told = useRef(0);
    const {chat, messages} = state;
    const mark = n => {                                 // the server keeps what you have seen; a test or the gallery (poll 0) none
      if (!poll || !chatId || n <= told.current) return;
      told.current = n; call("/seen", {id: chatId, n}).catch(() => {});
    };
    const load = useCallback(async () => {
      if (!chatId) return;
      const found = await read(chatId);
      if (!found.ok) return;
      setState(found);
      setSince(old => old != null || found.seen == null || found.seen >= last(found.messages) ? old : found.seen);
      setSeen(old => old == null ? (found.seen != null ? found.seen : last(found.messages)) : atEnd.current ? last(found.messages) : old);
      if (atEnd.current) mark(last(found.messages));
    }, [chatId]);
    useEffect(() => {                                   // opens a chat from its spec, once
      if (chatId || !open) return;
      api.post(WHERE + "/open", open).then(found => { if (found.ok) setChatId(found.chat.id); }).catch(() => {});
    }, []);
    useEffect(() => {
      load();
      if (!poll || !chatId) return;
      return whileShown(load, poll);
    }, [chatId]);
    useLayoutEffect(() => {                             // new messages: follow them at the bottom, else offer ↓ new
      const el = list.current; if (!el) return;
      if (atEnd.current) el.scrollTop = el.scrollHeight; else setAway(true);
    }, [last(messages)]);
    useEffect(() => {                                   // the list's height changes (the slot's view opens or grows), so stay at the end if you were there
      const el = list.current; if (!el || typeof ResizeObserver === "undefined") return;
      const watch = new ResizeObserver(() => { if (atEnd.current) el.scrollTop = el.scrollHeight; });
      watch.observe(el);
      return () => watch.disconnect();
    }, []);
    const scrolled = () => {
      setMenu(null);
      const el = list.current; atEnd.current = el.scrollHeight - el.scrollTop - el.clientHeight < NEAR;
      if (atEnd.current) { setAway(false); setSeen(last(messages)); mark(last(messages)); }
    };
    const quoted = text => boxRef.current && boxRef.current.quote(text);
    const down = () => { list.current.scrollTop = list.current.scrollHeight; };
    const sendIt = async body => {
      setBusy(true);
      try {
        const sent = await send(chatId, body);
        if (!sent.ok) return false;
        atEnd.current = true; setSince(-1); await load(); return true;
      } finally { setBusy(false); }
    };
    const pressing = useRef(false);
    const act = (path, extra) => async () => {          // a press: the chat's own call, then what it says; one at a time
      if (pressing.current) return;
      pressing.current = true;
      try {
        const answer = await call(path, {id: chatId, ...extra});
        setNote(answer && answer.ok === false && answer.message ? answer.message : "");
        await load();
        if (path === "/close" && answer && answer.ok && onEnded) onEnded();
      } finally { pressing.current = false; }
    };
    const startAgain = () => busy ? null : sendIt({start: true});
    const divider = since != null && since >= 0 ? since : seen;   // the divider: since the chat opened, else since you scrolled away
    const ended = chat && chat.state === "ended", fresh = divider != null && divider > 0
      ? messages.find(m => m.n > divider && m.who !== "you") : null;
    const tail = messages[messages.length - 1];
    const settledAt = m => cardsOff || messages.some(one => one.n > m.n && (one.who === "you" || ((chat || {}).settles || []).includes(one.kind)));   // the card's wait is over, or cardsOff: the page asks for it elsewhere, so no card draws its button
    return html`<section class="cht" aria-label=${title}>
      <div class="cht-head"><div class="cht-av ses" aria-hidden="true">${letter}</div><b>${title}</b><span class="g"></span>
        ${chat && !ended && !chat.borrowed ? html`<button class="small cht-end" aria-label="End chat session" onClick=${act("/close")}>End chat session</button>` : ""}
        ${onClose ? html`<button class="xmark" aria-label="Close the chat" onClick=${onClose}></button>` : ""}</div>
      <div class="cht-list" ref=${list} onScroll=${scrolled} role="log" aria-live="polite">
        ${messages.map((m, i) => html`${fresh === m ? html`<div class="cht-new"><span>New</span></div>` : ""}<${chatMessage.Message}
          key=${m.n} m=${m} last=${tail === m} settled=${settledAt(m)} chat=${chat || {}} run=${fresh !== m && chatMessage.joins(messages[i - 1], m)}
          onMenuDown=${e => { picked.current = chatMenu.grab(e); }} onMenu=${(e, one) => setMenu(chatMenu.place(e, one, picked.current))}
          onHold=${(e, one) => chatMenu.hold(e, at => setMenu(chatMenu.place(at, one, chatMenu.words(at.currentTarget))))} onRelease=${chatMenu.release}
          onCard=${onCard} onUndo=${message => act("/undo", {n: message.n})()} onQuote=${quoted}
          onStop=${act("/stop")} onStart=${startAgain}/>`)}
        ${state.busy && !ended ? html`<${chatMessage.Working} words=${chatMessage.workingWords(messages, state.now)} since=${state.nowSince}
          onStop=${chat && !chat.borrowed ? act("/stop") : null}/>` : ""}
        ${state.noAnswer ? html`<div class="cht-sys">No answer after 10 minutes.${onTerm && ONLINE ? html` <button class="cht-link"
          onClick=${() => onTerm(chatId)}>Open terminal</button>` : ""}</div>` : ""}
        ${note ? html`<div class="cht-sys cht-note" role="alert">${note}</div>` : ""}
        ${ended ? html`<div class="cht-sys">This chat has ended.</div>` : ""}
      </div>
      ${menu ? html`<${chatMenu.Menu} at=${menu} onQuote=${quoted} onClose=${() => setMenu(null)}/>` : ""}
      ${away ? html`<button class="cht-newbtn" onClick=${down}>↓ new</button>` : ""}
      ${slot}
      ${ended ? "" : html`<${chatBox.Box} chatId=${chatId || "none"} busy=${busy || !chatId} onSend=${sendIt} boxRef=${boxRef} quote=${quote} onUnquote=${onUnquote}
        off=${typeof off === "function" ? off(chat) : off}/>`}
    </section>`;
  }

  const draw = (el, props) => render(html`<${Chat} ...${props}/>`, el);

  // the gallery's fixtures: a thread of every kind, a made-up use's card (a spec's buttons), a hold, a send not made
  const at = hm => `2026-10-20T${hm}:00Z`;
  const msg = (n, hm, who, kind, text, fields = {}) => ({n, at: at(hm), who, kind, text, fields});
  const base = {id: "ab12cd34", spec: "demo", state: "started", hold: "", view: "", buttons: {plan: ["Build it", "Not now"]}};
  const data = (messages, extra = {}) => ({data: {chat: base, messages, live: null, busy: false, now: "", nowSince: "", noAnswer: false, ...extra}, poll: 0, title: "Demo chat",
    read: async () => ({ok: false})});   // shown as it is: nothing is read
  const thread = [
    msg(1, "01:48", "session", "plan", "1. Partitions older than 90 days are dropped\n2. A locked partition is tried again, 10 tries", {label: "Plan ready · 2 criteria"}),
    msg(2, "01:52", "you", "say", "Which table holds the partitions?"),
    msg(3, "01:52", "session", "say", "`stock_retention_partition`, one per day. The job drops the oldest after a lock try:\n- 50 ms per try, 10 tries\n- then it skips that day and logs it **once**",
      {sources: [{label: "RetentionJob:88", link: ""}, {label: "ABC-4816", link: "https://example.test/ABC-4816"}]}),
    msg(4, "01:53", "you", "say", "> 50 ms per try, 10 tries\nMake it 20 tries, the night job has time."),
    msg(5, "01:53", "session", "changed", "Changed plan criterion 2", {old: "10 tries", new: "20 tries", undo: "t1"}),
    msg(6, "01:55", "session", "ask", "Keep 90 days from the order or from its delivery?\n\nThe ticket says \"90 days\". The parent says delivery."),
  ];
  const long = Array.from({length: 15}, (_, i) => `- line ${i + 1} of a long answer`).join("\n");
  return Object.assign(part("chat", {kind: "other", note: "One chat part for every use.", draw, frame: "chat-frame", states: {
    "empty": data([]),
    "thread": data(thread, {seen: 5}),
    "working": data([...thread.slice(0, 4), msg(7, "01:56", "session", "working", "Reading the ticket")], {busy: true, now: "reading the code"}),
    "working from its log": data(thread.slice(0, 4), {busy: true, now: "waiting for a helper: reading the Jira setup"}),
    "working and ticking": data(thread.slice(0, 4), {busy: true, now: "thinking", nowSince: new Date(Date.now() - 179e3).toISOString()}),
    "working, no words": data(thread.slice(0, 4), {busy: true}),
    "idle after working": data([...thread.slice(0, 4), msg(7, "01:56", "session", "working", "Reading the ticket")]),
    "a run": data([msg(1, "01:50", "session", "say", "I read the ticket."), msg(2, "01:51", "session", "say", "The job is `RetentionJob`."),
      msg(3, "01:53", "session", "say", "It drops the oldest partition after a lock try."), msg(4, "01:54", "you", "say", "And the tries?"),
      msg(5, "02:10", "session", "say", "Ten tries, 50 ms each.")]),
    "a long answer": data([msg(1, "01:50", "session", "say", long)]),
    "waits for usage": data([msg(1, "01:50", "app", "status", "Waits: week budget · Tue 23:30")]),
    "not sent": data([msg(1, "01:50", "you", "say", "Are you there?", {sent: false}), msg(2, "01:50", "app", "status", "Not sent: its session is gone.", {action: "start-and-send"})]),
    "busy": data([msg(1, "01:50", "you", "say", "Are you there?", {sent: false}), msg(2, "01:50", "app", "status", "Claude's servers were busy; not sent.", {action: "send-again"})]),
    "no answer": data([msg(1, "01:50", "you", "say", "Are you there?", {sent: true})], {noAnswer: true}),
    "ended": data([msg(1, "01:50", "session", "say", "Done.")], {chat: {...base, state: "ended"}}),
  }}), {Chat});
})();
