// ---------- chatmessage: one message of a chat's thread, by who wrote it and its kind ----------
// You and the session: a round mark, the name and the time, then the text (chattext.js); past 12 lines it folds
// ("Show all ›"). The session's say and ask have "Read in <sources>", Copy and Quote under them; an ask has the amber
// edge and, while it is the last message, "Waits for you". A changed line: old struck, new green, Undo where the session
// gave a token. A working line (typing dots, what it does now, Stop) shows only as the last message. The app's own
// lines (kind status) are centred, some with a button (Start the session and send). Any other kind is the use's: a
// light card with the buttons its spec lists. The look: mockups/chat-part2 (extra.css .cc-*).
const chatMessage = (() => {
  const {html, useState} = htmPreact;
  const FOLD = 12;                                      // lines: an answer past this folds
  const clock = at => new Date(at).toLocaleTimeString([], {hour: "2-digit", minute: "2-digit", hour12: false});
  const Mark = ({who, letter}) => html`<div class=${"cht-av " + (who === "you" ? "you" : "ses")} aria-hidden="true">${who === "you" ? "You" : letter}</div>`;
  const link = ({label, link: to}) => /^https?:\/\//.test(to || "")
    ? html`<a href=${to} target="_blank" rel="noopener">${label}</a>` : html`<span>${label}</span>`;

  const Text = ({text}) => {
    const [open, setOpen] = useState(false);
    const long = String(text || "").split("\n").length > FOLD;
    return html`<div class=${"cht-text" + (long && !open ? " folded" : "")} dangerouslySetInnerHTML=${{__html: chatText.html(text)}}></div>
      ${long && html`<button class="cht-link" onClick=${() => setOpen(!open)}>${open ? "Show less" : "Show all ›"}</button>`}`;
  };
  const Sources = ({sources}) => html`<span class="cht-src">Read in ${sources.map((one, i) =>
    html`${i ? (i === sources.length - 1 ? " and " : ", ") : ""}${link(one)}`)}</span>`;
  const Under = ({m, onQuote}) => {                        // sources, Copy and Quote under a message
    const [copied, setCopied] = useState(false);
    const copy = () => { navigator.clipboard.writeText(m.text).then(() => { setCopied(true); setTimeout(() => setCopied(false), 2000); }).catch(() => {}); };
    return html`<div class="cht-under">${(m.fields.sources || []).length ? html`<${Sources} sources=${m.fields.sources}/>` : ""}<span class="g"></span>
      <button class="cht-link muted" onClick=${copy}>${copied ? "Copied" : "Copy"}</button>
      <button class="cht-link muted" onClick=${() => onQuote(m.text)}>Quote</button></div>`;
  };
  const Attached = ({list}) => html`<div class="cht-files">${list.map(one =>
    html`<div><span class="cht-fi">${one.path && /\.txt$/.test(one.path) ? "≡" : "▣"}</span>${one.name}</div>`)}</div>`;
  const Head = ({m, name, waits}) => html`<div class="cht-n"><b>${m.who === "you" ? "You" : name}</b>
    <time>${clock(m.at)}</time>${waits ? html`<em>Waits for you</em>` : ""}</div>`;

  const Changed = ({m, onUndo}) => {
    const {old, new: now, undo, undone} = m.fields;
    return html`<div class="cht-chg"><span class="cht-dot"></span><span>${m.text}</span>
      ${old != null ? html`<s>${old}</s><span class="ar">→</span><ins>${now}</ins>` : ""}
      ${undone ? html`<span class="cht-done">Undone</span>` : undo ? html`<button class="cht-link" onClick=${() => onUndo(m)}>Undo</button>` : ""}
      <time>${clock(m.at)}</time></div>`;
  };
  const Working = ({m, live, letter, onStop}) => html`<div class="cht-m"><${Mark} who="session" letter=${letter}/><div class="cht-b">
    <div class="cht-typing" aria-hidden="true"><span></span><span></span><span></span></div>
    <div class="cht-wl">${live || m.text}${onStop ? html`<button class="cht-link stop" onClick=${onStop}>Stop</button>` : ""}</div></div></div>`;
  const Card = ({m, buttons, onCard}) => {                 // the use's own kind: its title, text and the buttons its spec lists
    return html`<div class="cht-card"><div class="cht-k">${m.fields.label || m.kind}</div>
      ${m.fields.title ? html`<div class="cht-t">${m.fields.title}</div>` : ""}
      ${m.text ? html`<${Text} text=${m.text}/>` : ""}
      ${buttons.length ? html`<div class="cht-acts">${buttons.map((label, i) =>
        html`<button class=${"small" + (i ? "" : " primary")} onClick=${() => onCard(m, label)}>${label}</button>`)}</div>` : ""}</div>`;
  };

  // m: the message; settled: a card whose wait is over (no buttons); last: it is the thread's last; chat: the record (its buttons); live: what the session does now
  const Message = ({m, last, chat, name = "Session", letter = "S", live, settled, onCard, onUndo, onQuote, onStop, onStart}) => {
    if (m.kind === "status") return html`<div class="cht-sys">${m.text}${m.fields.action ? html` <button class="cht-link"
      onClick=${onStart}>Start the session and send</button>` : ""}</div>`;
    if (m.kind === "changed") return html`<${Changed} m=${m} onUndo=${onUndo}/>`;
    if (m.kind === "working") return last ? html`<${Working} m=${m} live=${live} letter=${letter} onStop=${chat.borrowed ? null : onStop}/>` : null;
    const says = m.kind === "say" || m.kind === "ask", cards = settled ? [] : (chat.buttons || {})[m.kind];
    return html`<div class=${"cht-m" + (m.who === "you" ? " me" : "")}><${Mark} who=${m.who} letter=${letter}/><div class="cht-b">
      <${Head} m=${m} name=${name} waits=${m.kind === "ask" && last}/>
      ${m.fields.attachments && m.fields.attachments.length ? html`<${Attached} list=${m.fields.attachments}/>` : ""}
      ${m.kind === "ask" ? html`<div class="cht-ask"><${Text} text=${m.text}/></div>`
        : says ? html`<${Text} text=${m.text}/>` : html`<${Card} m=${m} buttons=${cards || []} onCard=${onCard}/>`}
      ${says && m.who === "session" ? html`<${Under} m=${m} onQuote=${onQuote}/>` : ""}</div></div>`;
  };
  return {Message, clock};
})();
