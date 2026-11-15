// ---------- draftview: the draft of a New ticket chat, as one row in the chat and as a view beside it (bin/newticket/) ----------
// The row sits in the chat's slot above the box (ui/newticket/): "Create in Jira · Task under API-1 · <title…>" with "Open ›" and
// "Create it" ("Update SHOP-12" for an edit). "Open ›" shows the view in the main view area, where My tickets' list was (not a
// sheet: the chat stays beside it and usable): the fields on the left (the title is the one you edit), the body in the middle as
// Jira will show it (ui/chat/chattext.js), "Create it" at the foot. Nothing is written to Jira before that press. A change the
// session makes redraws the body on the next read and shows "Updated <time> · <what> · Undo". A refusal shows its words; a
// ticket that may be the same asks "Create anyway". The look: mockups/ticket-popup.
const draftView = (() => {
  const {html, render, useState, useEffect, useRef} = htmPreact;
  const PATH = "/api/newticket", POLL = 3000;
  const get = (path, params) => api.get(path, params);
  const rendered = text => ({__html: chatText.html(text)});

  // the read of the draft, its version, the press of each button; first / told: a read and an answer to start with (the gallery)
  function useDraft({chat, first = null, told = null, poll = POLL, read = get, send = (path, body) => api.post(path, body)}) {
    const [shown, setShown] = useState(first), [said, setSaid] = useState(told), [busy, setBusy] = useState(false);
    const load = async () => {
      if (!chat) return;
      try { const found = await read(PATH + "/draft", {chat}); if (found.ok) setShown(found); } catch (failure) { /* the next read tries again */ }
    };
    const created = !!(said && said.ok);
    useEffect(() => {
      if (!first) void load();
      if (!poll || created) return undefined;           // a created ticket has no draft to read
      return whileShown(load, poll);
    }, [chat, created]);
    const version = useRef(shown && shown.version);
    useEffect(() => {                                   // a new draft: an old refusal is stale, "it changed" says why
      if (!shown || shown.version === version.current) return;
      version.current = shown.version;
      setSaid(old => old && (old.ok || old.changed) ? old : null);
    }, [shown && shown.version]);
    const press = (what, extra) => async () => {
      if (busy) return;
      setBusy(true);
      try {
        const answer = await send(`${PATH}/${what}`, {chat, version: shown.version, ...extra});
        if (what === "unlink") { await load(); return; }
        setSaid(answer);
        if (!answer.ok) await load();
      } finally { setBusy(false); }
    };
    return {chat, shown, said, setSaid, busy, press, load, send};
  }

  // the one create button of the row and the view: Create it, Update <key>, or Create anyway after a possible duplicate
  const Create = ({d}) => {
    const {shown, said, busy, press} = d, edit = shown.mode === "edit";
    return said && said.duplicate ? html`<button class="small primary" disabled=${busy} onClick=${press("create", {anyway: true})}>Create anyway</button>`
      : html`<button class="small primary" disabled=${busy} onClick=${press(edit ? "update" : "create")}>${edit ? `Update ${shown.key}` : "Create it"}</button>`;
  };

  function Row({d, onOpen}) {
    const {shown, said} = d;
    if (said && said.ok) return html`<div class="dvrow dvdone" role="status"><span class="ok">●</span> ${said.message}
      ${said.link ? html`<a href=${said.link} target="_blank" rel="noopener">Open in Jira ↗</a>` : ""}</div>`;
    if (!shown) return null;
    const edit = shown.mode === "edit", where = edit ? `Changing ${shown.key}` : `${shown.type || "Ticket"}${shown.parent ? " under " + shown.parent : ""}`;
    return html`<div class="dvrow" aria-label="The draft, before Create">
      <div class="dvt"><b>${edit ? "Update in Jira" : "Create in Jira"}</b><span class="dvw">· ${where}</span></div>
      <div class="dvt"><span class="dvs">${shown.summary || "(no title yet)"}</span></div>
      ${shown.missing && shown.missing.length ? html`<p class="dvwhy">Jira still needs: ${shown.missing.join(", ")}. Ask for it in the chat.</p>` : ""}
      ${said && !said.ok ? html`<p class="dvwhy" role="alert">${said.message}</p>` : ""}
      <div class="dvacts"><button class="small" onClick=${onOpen}>Open ›</button><${Create} d=${d}/></div></div>`;
  }

  const Field = ({label, children}) => html`<div class="dvf"><label>${label}</label><div class="dvv">${children}</div></div>`;

  function Title({d}) {
    const {shown, chat, send, load, setSaid} = d, [text, setText] = useState(shown.summary || "");
    useEffect(() => setText(shown.summary || ""), [shown.summary]);
    const commit = async () => {
      const summary = text.trim();
      if (summary === shown.summary) return;
      const answer = summary ? await send(`${PATH}/title`, {chat, summary}) : {ok: false, message: "A title cannot be empty."};
      if (!answer.ok) { setSaid(answer); setText(shown.summary || ""); }   // the field never shows a title Create it will not send
      await load();
    };
    return html`<input class="dvtitle" aria-label="Title" value=${text} onInput=${e => setText(e.target.value)} onBlur=${commit}
      onKeyDown=${e => e.key === "Enter" && e.target.blur()}/>`;
  }

  const Fields = ({d}) => {
    const {shown, busy, press} = d, edit = shown.mode === "edit";
    return html`<div class="dvfields">
      <${Field} label="Title"><${Title} d=${d}/><//>
      ${edit ? html`<div class="dvnote">Was: ${shown.before.summary}</div>` : html`
        <${Field} label="Type">${shown.type || "(not set)"}<//>
        <${Field} label=${shown.type === "Sub-task" ? "Parent" : "Epic"}>${shown.parent || "(none)"}<//>
        <${Field} label="Relates to">${shown.links.length ? shown.links.map(one => html`<div>${one}
          <button class="linkbtn" title="Take this link off the draft" aria-label=${"Remove " + one} disabled=${busy}
            onClick=${press("unlink", {key: one.split(" ").pop()})}>×</button></div>`) : "(none)"}<//>
        ${shown.like ? html`<${Field} label=${"Copied from " + shown.like}>${shown.copied.length ? shown.copied.join(" · ") : "nothing"}<//>` : ""}
        <${Field} label="Left empty">${shown.empty.length ? shown.empty.join(" · ") : "nothing"}<//>`}
      <div class="dvnote">The title is the only field you edit here. Everything else you change in the chat.</div></div>`;
  };

  // the note above the body: the newest change the session made since the view opened, with its Undo (the chat's own line)
  const Updated = ({change, noted, onUndo}) => !change || !(change.n > noted) ? null : html`<div class="dvupd" role="status">
    <b>Updated ${chatMessage.clock(change.at)}</b> · ${change.text.replace(/^Changed: /, "")} ·
    ${change.undone ? html`<span>Undone</span>` : change.undo != null ? html`<button class="cht-link" onClick=${onUndo}>Undo</button>` : ""}</div>`;

  // d: the useDraft result; noted: the number of the newest change at open; onClose: Close, × and Esc
  function View({d, noted = 0, onClose}) {
    const {shown, said, chat, send, load} = d, edit = shown.mode === "edit";
    const undo = async () => { await send("/api/chat/undo", {id: chat, n: shown.change.n}); await load(); };
    return html`<div class="dvsheet">
      <div class="dvhead"><div><b>${edit ? "Update in Jira" : "Create in Jira"}</b><small>${shown.lines[0]}${shown.links.map(one => " · " + one).join("")}</small></div>
        <button class="xmark" aria-label="Close" onClick=${onClose}></button></div>
      <div class="dvcols"><${Fields} d=${d}/>
        <div class="dvread"><${Updated} change=${shown.change} noted=${noted} onUndo=${undo}/>
          <div class="cht-text dvdoc" dangerouslySetInnerHTML=${rendered(shown.body || "(no body yet)")}></div>
          ${edit ? html`<details class="tkbody"><summary>The description now in Jira</summary>
            <div class="cht-text dvdoc" dangerouslySetInnerHTML=${rendered(shown.before.body || "(empty)")}></div></details>` : ""}</div></div>
      ${said && !said.ok ? html`<p class="dvwhy" role="alert">${said.message}</p>` : ""}
      <div class="dvfoot"><span>Nothing goes to Jira before Create it. Esc closes.</span>
        <div class="dvacts"><button onClick=${onClose}>Close</button><${Create} d=${d}/></div></div></div>`;
  }

  // the view's place: one section, the last child of My tickets' cell, outside #prs (its redraws never touch it)
  let closer = null, noted = 0;
  const place = () => {
    const cell = document.querySelector(".grid > .prsbox");
    if (!cell) return null;
    let el = document.getElementById("draftView");
    if (!el) {
      el = document.createElement("section");
      el.className = "draftview"; el.id = "draftView"; el.hidden = true; el.setAttribute("aria-label", "The draft, as Jira will show it");
      cell.appendChild(el);
    }
    return el;
  };
  function show(props) {                                // props: {d, onClose} to show it, null to take it away
    const el = place(), cell = el && el.parentNode;
    if (!el) return;
    if (!props) { render(null, el); el.hidden = true; cell.classList.remove("drafting"); closer = null; return; }
    if (el.hidden) noted = (props.d.shown.change || {}).n || 0;   // what was changed before it opened is not news
    el.hidden = false; cell.classList.add("drafting"); closer = props.onClose;
    render(html`<${View} d=${props.d} noted=${noted} onClose=${props.onClose}/>`, el);
    sideChat.fitTo(el);
  }
  document.addEventListener("keydown", e => {          // on the way up: a menu or a dialog on top closes first
    if (e.key === "Escape" && closer && !e.defaultPrevented) { e.preventDefault(); closer(); }
  });

  function Gallery({view, ...props}) {
    const d = useDraft(props);
    return view ? html`<div class="draftview"><${View} d=${d} noted=${view.noted} onClose=${() => {}}/></div>` : html`<${Row} d=${d} onOpen=${() => {}}/>`;
  }
  const draw = (el, props) => render(html`<${Gallery} ...${props}/>`, el);

  const body = "## User story\n\n**As a** shop developer\n**I want** a voided order to close its payment check\n\n## Words used here\n\n- *Hash:* a SHA-256 value, 64 hex characters.\n- `// pragma: allowlist secret` skips a line.\n\n## Behaviour\n\n| Test file | Lines |\n|---|---|\n| Sha256Test | 11 |\n\n## Acceptance criteria\n\n1. **Void a paid order**\n2. **Void a free order**";
  const create = {ok: true, mode: "create", key: "", version: 2, type: "Task", criteria: 6, body, parent: "SHOP-4100", like: "SHOP-4644",
    copied: ["Team", "Work stream", "Labels"], empty: ["Assignee", "Sprint"], change: null, ready: true,
    summary: "Close the payment check when an order is voided", links: ["relates to SHOP-4664"], missing: [], looksLike: "",
    lines: ["Task in SHOP, under SHOP-4100", "Copied from SHOP-4644: Team, Work stream, Labels. Assignee and sprint stay empty."]};
  const edit = {...create, mode: "edit", key: "SHOP-4987", lines: ["Changing SHOP-4987", "Its summary and description change; nothing else does."],
    before: {summary: "Close the payment check when an order is voided", body: "## Context\n\nA voided order keeps its payment check open."}, after: {summary: "Close a voided order's payment check, also one in flight"}};
  const change = {n: 2, at: "2026-10-20T01:52:00Z", text: "Changed: body → 74 lines", undo: "1", undone: false};
  const view = {noted: 1};
  const base = {chat: "ab12cd34", first: create, poll: 0};
  return Object.assign(part("draftview", {kind: "card", note: "The draft of a New ticket chat: its row, and the view beside the chat.", draw, frame: "draftview-frame", states: {
    "the row": base,
    "the view": {...base, view},
    "the view, updated": {...base, view, first: {...create, change}},
    "an edit": {...base, view, first: edit},
    "may be the same": {...base, first: {...create, looksLike: "SHOP-4512"},
      told: {ok: false, duplicate: "SHOP-4512", message: "SHOP-4512 looks close. Create anyway?"}},
    "Jira refused": {...base, told: {ok: false, message: "Jira refused: your login or its rights do not let you do this. Check your email and token on the setup page, then try again."}},
    "a field Jira needs": {...base, first: {...create, missing: ["Team"]}},
    "created": {...base, told: {ok: true, message: "SHOP-4999 created.", link: "https://example.test/browse/SHOP-4999"}},
  }}), {useDraft, Row, show, samples: {create, edit}});
})();
