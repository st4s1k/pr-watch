// ---------- draftfold: a draft a question names, its text in a fold under the question, with Copy ----------
// "Draft · <file name>", closed at first; open, the file's text as written (markdown as plain text, wrapped) and Copy,
// which puts the whole text on the clipboard and says "Copied" for 2 s. The text is read when the card draws (GET
// /api/tickets/draft, bin/tickets/drafts.py); a file that is gone says "Draft not found: <name>". Full width on the
// phone, as the card is; its text after the chevron's column, as every fold's (ui/foldpiece/). A ticket's card holds it
// under each question that names one (ui/ticketcard/), a round's questions too (ui/answerround/). The maintainer
// said yes (2026-10-16) to: the draft's text in a fold under the question, Copy next to it, no bare path.
const draftFold = (() => {
  const {html, render, useState, useEffect} = htmPreact;
  const PATH = "/api/tickets/draft";
  const fetched = ({key, name}) => api.get(PATH, {key, name})
    .catch(failure => ({ok: false, message: failure.message || "no answer"}));

  // k: the ticket whose folder holds it; name: its file name; read({key, name}): its {ok, text, message} (the
  // server's, by default)
  function DraftFold({k, name, read = fetched}) {
    const [got, setGot] = useState(null), [copied, setCopied] = useState(false);
    useEffect(() => { let on = true; read({key: k, name}).then(answer => on && setGot(answer)).catch(() => {}); return () => { on = false; }; },
      [k, name]);
    useEffect(() => { if (!copied) return undefined; const t = setTimeout(() => setCopied(false), 2000); return () => clearTimeout(t); },
      [copied]);
    const copy = () => navigator.clipboard.writeText(got.text).then(() => setCopied(true), () => {});
    const body = !got ? html`<p class="dfwait">Reading the draft…</p>`
      : !got.ok ? html`<p class="dfgone">${got.message || `Draft not found: ${name}`}</p>`
      : html`<pre class="dftext">${got.text}</pre><div class="dffoot"><button class="small" onClick=${copy}>${
        copied ? "Copied" : "Copy"}</button></div>`;
    return html`<details class="dfold"><summary>Draft · ${name}</summary><div class="dfbody">${body}</div></details>`;
  }

  // the folds of the drafts a question names (drafts: [{key, name}], or none), in the order it names them
  const folds = drafts => (drafts || []).map(d => html`<${DraftFold} key=${d.key + "/" + d.name} k=${d.key} name=${d.name}/>`);

  const draw = (el, {k = "ABC-8", name = "jira-comment-ABC-8.md", read}) =>
    render(html`<${DraftFold} k=${k} name=${name} read=${read}/>`, el);

  const comment = "Hi Nicu,\n\nWe added the chart values for **payments** under `helm/`:\n\n- replicas: 2\n- the new " +
    "env var `VOID_STATES`\n\nThe ticket stays with you; we did our part.";
  const says = answer => () => Promise.resolve(answer);
  return Object.assign(part("draftfold", {kind: "fold", note: "A draft under a question, closed at first.",
    lacks: {hover: "None. Not checked.", disabled: "None. Not checked.", busy: "None. Not checked."},
    draw, frame: "draftfold-frame", states: {
    normal: {read: says({ok: true, name: "jira-comment-ABC-8.md", text: comment})},
    error: {name: "notes.md", read: says({ok: false, message: "Draft not found: notes.md"})},
  }}), {DraftFold, folds});
})();
