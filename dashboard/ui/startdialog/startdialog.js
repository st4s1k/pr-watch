// ---------- Start on a ticket: how far PR Watch goes, asked in the page's dialog ----------
// Start on My tickets opens it (ui/mytickets/): "Start API-12 · the ticket's title", two radio rows and Cancel and Start. "Build it, then I decide": the session plans, builds and opens the PR, and the PR's findings wait for you
// in My PRs. "Fully automatic": the same, and its PRs get Auto-fix and Auto-push at their first push. It opens on the
// Fully automatic switch (answer.startFull, bin/tickets/automode.py); Escape, a click outside and Cancel start nothing. It
// answers {full} for Start, null for the rest. The page's ask() is the dialog; this part writes its body.
// Look: ~/.pr-watch-dev/mockups/specs/ticket-start-dialog-accepted.png (mockups/ticket-start-dialog, extra.css .dl-opt).
// A part of My tickets' plugin: dashboard/pages.py's LATER fetches it with ui/mytickets/.
const startDialog = (() => {
  const {html, render} = htmPreact;
  const OPTIONS = [
    {full: false, name: "Build it, then I decide",
      words: "Plan, build, tests and the PR. Its PRs wait for you: you read the findings and turn Auto-fix on in My PRs."},
    {full: true, name: "Fully automatic",
      words: "The same, and its PRs get Auto-fix and Auto-push from their first push: findings, comments, conflicts and pushes with nobody pressing anything."}];

  const heading = (key, title) => html`Start ${key} <span class="startsub">· ${title}</span>`;
  const Choices = ({full, onPick, group = "startmode"}) => html`<div role="radiogroup" aria-label="How far PR Watch goes">${OPTIONS.map(o =>
    html`<label class=${"startopt" + (o.full === full ? " on" : "")}><input type="radio" name=${group}
      checked=${o.full === full} onChange=${() => onPick(o.full)}/><div><b>${o.name}</b>${o.words}</div></label>`)}</div>`;

  // key, title: the ticket's; full: the choice to open on; the answer {full}, or null for Cancel
  async function choose({key, title, full = false}) {
    let picked = full;
    const body = () => render(html`<${Choices} full=${picked} onPick=${value => { picked = value; body(); }}/>`,
      document.getElementById("startChoices"));
    const asked = ask({title: `Start ${key}`, titleHtml: `Start ${esc(key)} <span class="startsub">· ${esc(title || "")}</span>`, body: '<div id="startChoices"></div>', focus: "start",
      buttons: [{label: "Cancel", value: "cancel"}, {label: "Start", value: "start", primary: true}]});
    body();
    return (await asked) === "start" ? {full: picked} : null;
  }

  // the UI kit draws the dialog as the page does: its head, body and foot in the dialog's box
  const draw = (el, {key, title, full}) => render(html`<div class="dialog open"><div class="box"><div class="head"><h2>${heading(key, title)}</h2></div>
    <div class="body"><${Choices} full=${full} onPick=${() => {}} group=${"startmode" + full}/></div>
    <div class="foot"><button>Cancel</button><button class="primary">Start</button></div></div></div>`, el);

  const ticket = {key: "API-209", title: "Limits: audit log for limit changes"};
  return Object.assign(part("startdialog", {kind: "dialog", note: "Start on a ticket: how far PR Watch goes.", draw, frame: "startdialog-frame", states: {
    "Build it, then I decide": {...ticket, full: false},
    "Fully automatic": {...ticket, full: true},
  }}), {choose});
})();
