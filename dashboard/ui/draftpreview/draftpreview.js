// ---------- draftpreview: the draft of a New ticket chat, before Create (bin/newticket/) ----------
// In the chat's slot above the reply box (ui/newticket/): two lines (what the ticket is and where, what Create copies and
// leaves), the summary, the body in a fold ("The body, as Jira will show it · K criteria"), and "Create it" ("Update
// SHOP-12" for an edit, whose summary shows before and after). Nothing is written to Jira before that press. A refusal
// shows its words; a ticket that may be the same asks "Create anyway". It reads GET /api/newticket/draft every few seconds,
// so a change the session makes shows at once. The look: mockups/new-ticket (extra.css .pvbox, .pvh, .pvs, .pvt, .nacts, .diff).
const draftPreview = (() => {
  const {html, render, useState, useEffect, useRef} = htmPreact;
  const PATH = "/api/newticket", POLL = 3000;
  const get = (path, params) => api.get(path, params);

  const Body = ({shown}) => html`<details class="tkbody"><summary>The body, as Jira will show it${shown.criteria ? ` · ${shown.criteria} criteria` : ""}</summary>
    <div class="cht-text" dangerouslySetInnerHTML=${{__html: chatText.html(shown.body || "(no body yet)")}}></div></details>`;
  const Diff = ({shown}) => html`<div class="tkdiff"><div class="tkdl"><b>${shown.key}</b> · Summary</div>
    <div class="del">− ${shown.before.summary}</div><div class="add">+ ${shown.after.summary}</div></div>
    <details class="tkbody"><summary>The description now in Jira</summary>
      <div class="cht-text" dangerouslySetInnerHTML=${{__html: chatText.html(shown.before.body || "(empty)")}}></div></details>`;

  // chat: the chat's id; first / told: a read and an answer to show at first (the gallery); poll: ms between reads, 0 none
  function Preview({chat, first = null, told = null, poll = POLL, read = get, send = (path, body) => api.post(path, body), onDone = () => {}}) {
    const [shown, setShown] = useState(first), [said, setSaid] = useState(told), [busy, setBusy] = useState(false);
    const load = async () => {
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
        if (answer.ok) onDone(answer); else await load();
      } finally { setBusy(false); }
    };
    if (said && said.ok) return html`<div class="tkpv tkdone" role="status"><span class="ok">●</span> ${said.message}
      ${said.link ? html`<a href=${said.link} target="_blank" rel="noopener">Open in Jira ↗</a>` : ""}</div>`;
    if (!shown) return null;
    const edit = shown.mode === "edit";
    return html`<div class="tkpv" aria-label="The draft, before Create">
      <div class="tkh">${edit ? "Update in Jira" : "Create in Jira"}</div>
      <div class="tkwhere">${shown.lines[0]}</div>
      ${shown.links.length ? html`<div class="tklinks">${shown.links.map(one => html`<span class="tklink">${one}
        <button class="linkbtn" title="Take this link off the draft" aria-label=${"Remove " + one} disabled=${busy} onClick=${press("unlink", {key: one.split(" ").pop()})}>×</button></span>`)}</div>` : ""}
      <div class="tkcopied">${shown.lines[1]}</div>
      ${edit ? html`<${Diff} shown=${shown}/>` : html`<div class="tksum">${shown.summary || "(no summary yet)"}</div>`}
      <${Body} shown=${shown}/>
      ${shown.missing && shown.missing.length ? html`<p class="tkwhy">Jira still needs: ${shown.missing.join(", ")}. Ask for it in the chat.</p>` : ""}
      ${said && !said.ok ? html`<p class="tkwhy" role="alert">${said.message}</p>` : ""}
      <div class="tkacts">
        ${said && said.duplicate ? html`<button class="small primary" disabled=${busy} onClick=${press("create", {anyway: true})}>Create anyway</button>`
          : html`<button class="small primary" disabled=${busy} onClick=${press(edit ? "update" : "create")}>${edit ? `Update ${shown.key}` : "Create it"}</button>`}
      </div></div>`;
  }


  const draw = (el, props) => render(html`<${Preview} ...${props}/>`, el);

  const body = "## Context\n\nA voided order keeps its payment check open.\n\n## Acceptance criteria\n\n1. **Void a paid order**\n2. **Void a free order**";
  const create = {ok: true, mode: "create", key: "", version: 2, type: "Task", criteria: 6, body,
    summary: "Close the payment check when an order is voided", links: ["relates to SHOP-4664"], missing: [], looksLike: "",
    lines: ["Task in SHOP, under SHOP-4100", "Copied from SHOP-4644: Team, Work stream, Labels. Assignee and sprint stay empty."]};
  const edit = {...create, mode: "edit", key: "SHOP-4987", lines: ["Changing SHOP-4987", "Its summary and description change; nothing else does."],
    before: {summary: "Close the payment check when an order is voided", body: "## Context\n\nA voided order keeps its payment check open."}, after: {summary: "Close a voided order's payment check, also one in flight"}};
  return Object.assign(part("draftpreview", {kind: "card", note: "The draft of a New ticket chat.", draw, frame: "draftpreview-frame", states: {
    "a new ticket": {chat: "ab12cd34", first: create, poll: 0},
    "an edit, before and after": {chat: "ab12cd34", first: edit, poll: 0},
    "a ticket that may be the same": {chat: "ab12cd34", first: {...create, looksLike: "SHOP-4512"}, poll: 0,
      told: {ok: false, duplicate: "SHOP-4512", message: "SHOP-4512 looks close. Create anyway?"}},
    "Jira refused": {chat: "ab12cd34", first: create, poll: 0, told: {ok: false, message: "Jira refused: your login or its rights do not let you do this. Check your email and token on the setup page, then try again."}},
    "a field Jira needs": {chat: "ab12cd34", first: {...create, missing: ["Team"]}, poll: 0},
    "created": {chat: "ab12cd34", first: create, poll: 0, told: {ok: true, message: "SHOP-4999 created.", link: "https://example.test/browse/SHOP-4999"}},
  }}), {Preview, samples: {create, edit}});
})();
