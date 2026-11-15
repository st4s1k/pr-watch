// ---------- chatmessage: one message of a chat's thread, by who wrote it and its kind ----------
// You and the session: a bubble (yours at the right, the session's at the left, no mark and no name: the chat's head
// says who), the text (chattext.js) and the time inside at its bottom right; past 12 lines of source it folds (ui/fold/'s box, "Show all ›") when its drawn lines are cut.
// The session's say and ask have "Read in <sources>" as the bubble's last line and, pointed at, Copy and Quote on its
// top edge; a right click or a long press opens the menu (chatmenu.js). An ask has the amber edge and, while it is the last message,
// "Waits for you" before the time. The time is drawn on the bubble's corner; a hidden spacer of its words ends the last
// line, so the text never runs under it. A message of the same sender less than 5 minutes after the one before (joins)
// sits closer. A changed line: old struck, new green, Undo where the session gave a token. The working line (typing
// dots, what it does now and for how long, Stop) is drawn by the chat at the list's end while the session is busy; a
// message of kind working only gives its words (workingWords). The app's own lines (kind status) are centred, some
// with a button (Start the session and send). Any other kind is the use's: a bubble with its label, title and the
// buttons its spec lists. The look: mockups/chat-compact (extra.css .mk5f, .mk6-*).
const chatMessage = (() => {
  const {html, useState, useEffect, useRef} = htmPreact;
  const FOLD = 12;                                      // lines: an answer past this folds
  const RUN = 5 * 60e3;                                 // ms: messages of one sender closer than this sit together
  const clock = at => new Date(at).toLocaleTimeString([], {hour: "2-digit", minute: "2-digit", hour12: false});
  const bubble = m => !["status", "changed", "working"].includes(m.kind);
  const joins = (before, m) => !!before && bubble(before) && bubble(m) && before.who === m.who && Date.parse(m.at) - Date.parse(before.at) < RUN;
  const spacer = words => `<span class="cht-sp" aria-hidden="true">${esc(words)}</span>`;   // as wide as the time: ends the last line
  const Spacer = ({words}) => html`<span class="cht-sp" aria-hidden="true">${words}</span>`;
  const link = ({label, link: to}) => /^https?:\/\//.test(to || "")
    ? html`<a href=${to} target="_blank" rel="noopener">${label}</a>` : html`<span>${label}</span>`;

  const Text = ({text, words}) => {                      // words: the time's words, when the spacer ends this text
    const box = useRef(null);
    const [open, setOpen] = useState(false), [over, setOver] = useState(null);   // over: measured folded, null until it is on the page
    const lines = String(text || "").split("\n").length > FOLD;
    useEffect(() => { const el = box.current; if (lines && el) setOver(el.scrollHeight > el.clientHeight + 1); }, [text]);
    const long = lines && over !== false;                // lines the text draws may be fewer than its source's: only a cut one folds
    return html`<div class=${"cht-text" + (long && !open ? " fold" : "")} data-fold="" ref=${box} dangerouslySetInnerHTML=${{__html: chatText.html(text, words && !long ? spacer(words) : "")}}></div>
      ${long && html`<div class="cht-more"><button class="cht-link" onClick=${() => setOpen(!open)}>${open ? "Show less" : "Show all ›"}</button>${words ? html`<${Spacer} words=${words}/>` : ""}</div>`}`;
  };
  const Sources = ({sources, words}) => html`<span class="cht-src">Read in ${sources.map((one, i) =>
    html`${i ? (i === sources.length - 1 ? " and " : ", ") : ""}${link(one)}`)}<${Spacer} words=${words}/></span>`;
  const Hover = ({m, onQuote}) => {                      // Copy and Quote on the bubble's top edge, shown when pointed at
    const [copied, setCopied] = useState(false);
    const copy = () => { navigator.clipboard.writeText(m.text).then(() => { setCopied(true); setTimeout(() => setCopied(false), 2000); }).catch(() => {}); };
    return html`<span class="cht-hov"><button class="cht-link muted" onClick=${copy}>${copied ? "Copied" : "Copy"}</button>·
      <button class="cht-link muted" onClick=${() => onQuote(m.text)}>Quote</button></span>`;
  };
  const Attached = ({list}) => html`<div class="cht-files">${list.map(one =>
    html`<div><span class="cht-fi">${one.path && /\.txt$/.test(one.path) ? "≡" : "▣"}</span>${one.name}</div>`)}</div>`;

  const Changed = ({m, onUndo}) => {
    const {old, new: now, undo, undone} = m.fields;
    return html`<div class="cht-chg"><span class="cht-dot"></span><span class="cht-cw">${m.text}
        ${old != null ? html`<s>${old}</s><span class="ar">→</span><ins>${now}</ins>` : ""}</span>
      ${undone ? html`<span class="cht-done">Undone</span>` : undo ? html`<button class="cht-link" onClick=${() => onUndo(m)}>Undo</button>` : ""}
      <time>${clock(m.at)}</time></div>`;
  };
  const sinceWords = seconds => {                         // "40 s", "2 min 59 s", "1 h 05 min"
    const s = Math.max(0, Math.floor(seconds)), m = Math.floor(s / 60), h = Math.floor(m / 60);
    return h ? `${h} h ${String(m % 60).padStart(2, "0")} min` : m ? `${m} min ${String(s % 60).padStart(2, "0")} s` : `${s} s`;
  };
  // the session's own words (its last working message, when it is the thread's last), else what its log shows it does (live.now, first letter up)
  const workingWords = (messages, now) => {
    const own = messages[messages.length - 1];
    return own && own.kind === "working" && own.text ? own.text : (now || "").replace(/^./, c => c.toUpperCase());
  };
  const Working = ({words, since, onStop}) => {          // words: "" for the dots alone; since: when it began, ticking
    const [, tick] = useState(0);
    useEffect(() => since ? whileShown(() => tick(n => n + 1), 1000) : undefined, [since]);
    const began = Date.parse(since), time = words && began ? sinceWords((Date.now() - began) / 1000) : "";
    return html`<div class="cht-work">
      <div class="cht-typing" aria-hidden="true"><span></span><span></span><span></span></div>
      <div class="cht-wl">${words}${time ? ` \u00b7 ${time}` : ""}${onStop ? html`<button class="cht-link stop" onClick=${onStop}>Stop</button>` : ""}</div></div>`;
  };
  // the use's own kind: its label, title, text and the buttons its spec lists (the time's spacer ends the buttons, else the text)
  const Card = ({m, buttons, words, onCard}) => html`<div class="cht-k">${m.fields.label || m.kind}</div>
    ${m.fields.title ? html`<div class="cht-t">${m.fields.title}</div>` : ""}
    ${m.text || !buttons.length ? html`<${Text} text=${m.text} words=${buttons.length ? "" : words}/>` : ""}
    ${buttons.length ? html`<div class="cht-acts">${buttons.map((label, i) =>
      html`<button class=${"small" + (i ? "" : " primary")} onClick=${() => onCard(m, label)}>${label}</button>`)}<${Spacer} words=${words}/></div>` : ""}`;

  // m: the message; settled: a card whose wait is over (no buttons); last: it is the thread's last; chat: the record (its buttons);
  // run: it follows the same sender's message closely; onMenuDown(e), onMenu(e, m), onHold(e, m), onRelease(): the bubble's mouse down, right click,
  // finger down and finger up (say and ask)
  const Message = ({m, last, chat, settled, run, onCard, onUndo, onQuote, onStop, onStart, onMenuDown, onMenu, onHold, onRelease}) => {
    if (m.kind === "status") return html`<div class="cht-sys">${m.text}${m.fields.action ? html` <button class="cht-link"
      onClick=${onStart}>${m.fields.action === "send-again" ? "Send again" : "Start the session and send"}</button>` : ""}</div>`;
    if (m.kind === "changed") return html`<${Changed} m=${m} onUndo=${onUndo}/>`;
    if (m.kind === "working") return null;
    const says = m.kind === "say" || m.kind === "ask", theirs = says && m.who === "session", waits = m.kind === "ask" && last;
    const buttons = settled ? [] : (chat.buttons || {})[m.kind] || [], sources = (m.fields.sources || []).filter(() => theirs);
    const words = (waits ? "Waits for you " : "") + clock(m.at);
    const own = sources.length ? "" : words;           // who ends its last line with the spacer: the sources, else the text
    const text = m.kind === "ask" ? html`<div class="cht-ask"><${Text} text=${m.text} words=${own}/></div>` : html`<${Text} text=${m.text} words=${own}/>`;
    return html`<div class=${"cht-m" + (m.who === "you" ? " me" : "") + (run ? " run" : "") + (says ? "" : " cht-card")}
      onMouseDown=${says ? onMenuDown : null} onContextMenu=${says ? e => onMenu(e, m) : null}
      ontouchstart=${says ? e => onHold(e, m) : null} ontouchend=${says ? onRelease : null} ontouchmove=${says ? onRelease : null} ontouchcancel=${says ? onRelease : null}>
      ${m.fields.attachments && m.fields.attachments.length ? html`<${Attached} list=${m.fields.attachments}/>` : ""}
      ${says ? text : html`<${Card} m=${m} buttons=${buttons} words=${words} onCard=${onCard}/>`}
      ${sources.length ? html`<${Sources} sources=${sources} words=${words}/>` : ""}
      <span class="cht-time">${waits ? html`<em>Waits for you</em> ` : ""}<time>${clock(m.at)}</time></span>
      ${theirs ? html`<${Hover} m=${m} onQuote=${onQuote}/>` : ""}</div>`;
  };
  return {Message, Working, workingWords, clock, joins};
})();
