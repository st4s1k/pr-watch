// ---------- chatbox: the reply box of a chat: your words, what you attach, Send ----------
// Return adds a line; ⌘Return or the paper plane sends. The plus opens a menu: Picture or file… (any number, up to 8 MB each) or
// Text… (its own field and an optional name, so a long text stays out of the message). A paste over 500 characters
// becomes a text row at once; its "Keep it in the message" puts it back as you typed. Each attachment is a row above
// the words: show (a text), ×. The draft stays per chat (localStorage). The session reads each text and file whole, by
// where PR Watch kept it (bin/chat/session.py). The look: mockups/chat-part2 (.cc-in, .menu, .tx).
const chatBox = (() => {
  const {html, useState, useRef, useEffect, useLayoutEffect} = htmPreact;
  const LONG = 500;                                     // characters: a paste past this becomes a text row
  const BIGGEST = 8 << 20;                              // bytes of one file: bin/chat/session.py's MAX_FILE
  const KEY = id => `pr-watch-chat-draft-${id}`;
  const keep = (id, text) => { try { text ? localStorage.setItem(KEY(id), text) : localStorage.removeItem(KEY(id)); } catch (e) {} };
  const kept = id => { try { return localStorage.getItem(KEY(id)) || ""; } catch (e) { return ""; } };
  const grow = box => { box.style.height = "auto"; box.style.height = box.scrollHeight + "px"; };   // CSS caps it
  const count = text => `${text.length.toLocaleString("en-US")} characters`;
  const read = file => new Promise((done, fail) => {
    const reader = new FileReader();
    reader.onload = () => done(String(reader.result).split(",")[1] || "");
    reader.onerror = () => fail(reader.error);
    reader.readAsDataURL(file);
  });

  const Row = ({row, onShow, onKeep, onDrop}) => {
    const text = row.kind === "text";
    return html`<div class="cht-row"><span class="cht-fi">${text ? "≡" : "▣"}</span>
      <span class="cht-fn">${text ? `Text: ${row.name || (row.pasted ? "pasted text" : "untitled")}` : row.name}</span>
      <span class="cht-fm">${text ? count(row.text) : row.picture ? "picture" : "file"}</span>
      ${row.pasted ? html`<button class="cht-link" onClick=${onKeep}>Keep it in the message</button>` : ""}
      ${text ? html`<button class="cht-link" onClick=${onShow}>${row.shown ? "hide" : "show"}</button>` : ""}
      <button class="cht-link muted" aria-label=${"Remove " + (row.name || "the text")} onClick=${onDrop}>×</button></div>
      ${row.shown ? html`<pre class="cht-shown">${row.text}</pre>` : ""}`;
  };
  const AddText = ({onAttach, onCancel}) => {              // the "Add a text" panel
    const [name, setName] = useState(""), [text, setText] = useState("");
    return html`<div class="cht-add"><div class="cht-addh"><b>Add a text</b><button class="cht-link muted" aria-label="Cancel" onClick=${onCancel}>×</button></div>
      <label class="cht-addr">Name <input value=${name} onInput=${e => setName(e.currentTarget.value)} placeholder="optional"/></label>
      <textarea aria-label="The text" placeholder="Paste or write the text" value=${text} onInput=${e => setText(e.currentTarget.value)}></textarea>
      <div class="cht-addf"><span>${count(text)} · the session reads it whole</span><span class="g"></span>
        <button class="small" onClick=${onCancel}>Cancel</button>
        <button class="small primary" disabled=${!text.trim()} onClick=${() => onAttach({name: name.trim(), text})}>Attach</button></div></div>`;
  };

  // chatId: the draft's key; busy: a send runs; onSend({text, texts, files}) -> a promise of true when it went;
  // boxRef: {current} gets {quote(text)}, for a message's Quote; off: why the box is off (text), "" while it is on:
  // the field and Send are disabled and the field says why; quote: {head, words} above the field (a row of a card,
  // ui/askrow/), sent in front of your words as a quote and dropped by onUnquote (×, or a send)
  const Box = ({chatId, busy = false, onSend, boxRef, text = "", rows: first = [], off = "", quote = null, onUnquote = () => {}}) => {
    const area = useRef(null), file = useRef(null);
    const [rows, setRows] = useState(first), [menu, setMenu] = useState(false), [adding, setAdding] = useState(false), [why, setWhy] = useState("");
    const [has, setHas] = useState(!!text);
    const put = value => { area.current.value = value; grow(area.current); keep(chatId, value); setHas(!!value.trim()); };
    useLayoutEffect(() => { put(area.current.value || text || kept(chatId)); }, [chatId]);   // what you typed while the chat opened stays
    useEffect(() => {
      if (boxRef) boxRef.current = {quote: said => { put(`${area.current.value ? area.current.value + "\n" : ""}${said.split("\n").map(line => "> " + line).join("\n")}\n`); area.current.focus(); }};
    });
    useEffect(() => {                                   // a click elsewhere closes the menu
      if (!menu) return;
      const close = event => { if (!event.target.closest(".cht-menu, .cht-attach")) setMenu(false); };
      document.addEventListener("click", close); return () => document.removeEventListener("click", close);
    }, [menu]);
    const add = row => setRows(list => [...list, row]);
    const send = async () => {
      const said = area.current.value.trim();
      if (off || busy || (!said && !rows.length)) return;
      const quoted = quote ? `${[quote.head, ...(quote.words ? quote.words.split("\n") : [])].map(line => "> " + line).join("\n")}\n\n` : "";
      const ok = await onSend({text: quoted + said, texts: rows.filter(r => r.kind === "text").map(({name, text}) => ({name, text})),
        files: rows.filter(r => r.kind === "file").map(({name, b64}) => ({name, b64}))});
      if (ok) { setRows([]); put(""); if (quote) onUnquote(); }
    };
    const pasted = event => {
      const said = event.clipboardData && event.clipboardData.getData("text");
      if (said && said.length > LONG) { event.preventDefault(); add({kind: "text", name: "", text: said, pasted: true}); }
    };
    const chosen = async event => {
      const input = event.currentTarget;
      setWhy("");
      for (const one of Array.from(input.files)) {
        if (one.size > BIGGEST) { setWhy(`${one.name} is over 8 MB: send it another way.`); continue; }
        add({kind: "file", name: one.name, b64: await read(one), picture: /^image\//.test(one.type)});
      }
      input.value = "";
    };
    const keepIn = (row, i) => { put(`${area.current.value}${area.current.value ? "\n" : ""}${row.text}`); setRows(rows.filter((_, j) => j !== i)); };
    const ready = !off && !busy && (has || rows.length > 0);
    return html`<div class="cht-in">
      ${adding ? html`<${AddText} onCancel=${() => setAdding(false)} onAttach=${row => { add({kind: "text", ...row}); setAdding(false); }}/>` : ""}
      ${rows.length ? html`<div class="cht-rows">${rows.map((row, i) => html`<${Row} row=${row} onKeep=${() => keepIn(row, i)}
        onShow=${() => setRows(rows.map((r, j) => j === i ? {...r, shown: !r.shown} : r))} onDrop=${() => setRows(rows.filter((_, j) => j !== i))}/>`)}</div>` : ""}
      ${quote ? html`<div class="cht-quote"><b>${quote.head}</b><span>${quote.words}</span>
        <button class="cht-link muted cht-x" aria-label="Remove the quote" onClick=${onUnquote}>×</button></div>` : ""}
      <textarea ref=${area} aria-label="Message" placeholder=${off || "Message"} disabled=${!!off} maxlength="20000" onPaste=${pasted}
        onInput=${event => { grow(event.currentTarget); keep(chatId, event.currentTarget.value); setHas(!!event.currentTarget.value.trim()); }}
        onKeyDown=${event => { if (event.key === "Enter" && (event.metaKey || event.ctrlKey) && !event.isComposing) { event.preventDefault(); send().catch(() => {}); } }}></textarea>
      ${why ? html`<p class="cht-why" role="alert">${why}</p>` : ""}
      <div class="cht-bar"><span class="cht-attachw"><button class=${"cht-ico cht-attach" + (menu ? " on" : "")} aria-label="Attach" title="Attach" aria-haspopup="menu" aria-expanded=${menu} disabled=${!!off}
          onClick=${() => setMenu(!menu)}><svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg></button>
        ${menu ? html`<div class="cht-menu" role="menu">
          <button role="menuitem" onClick=${() => { setMenu(false); file.current.click(); }}><span class="cht-fi">▣</span><span><b>Picture or file…</b>a screenshot, a log file</span></button>
          <button role="menuitem" onClick=${() => { setMenu(false); setAdding(true); }}><span class="cht-fi">≡</span><span><b>Text…</b>pasted text: a thread, notes, a log</span></button></div>` : ""}
        <input ref=${file} type="file" multiple hidden onChange=${chosen}/></span>
        <span class="g"></span>
        <button class=${"cht-ico cht-send" + (ready ? " ready" : "")} aria-label="Send" title="Send (⌘Return)" disabled=${!ready} onClick=${send}>
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21.5 2.5 10.5 13.5"/><path d="M21.5 2.5l-7 19-4-8-8-4z"/></svg></button></div></div>`;
  };
  return {Box};
})();
