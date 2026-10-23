// ---------- "Where it is": the list, Done, Now and To go, of a PR's map and a ticket's (ui/statemap/statemap.js, mapticket.js) ----------
// List draws the rows of mapRows.rows(). A done or now row opens its when, by and why (shown, toggle(key)); its `detail` is a
// string, or markup where the map adds to it; `rounds`, a review map's Reviewing now: one grey line under it for each. tone: now is amber while it waits, blue while it runs, green once it ended.
const mapList = (() => {
  const {html, useState} = htmPreact;

  // which rows show their detail, and the box of the diagram that opens its row: {shown, toggle(key), reveal(list, name)}
  const useShown = () => {
    const [shown, setShown] = useState({});
    const set = (key, to) => setShown(was => Object.assign({}, was, {[key]: to}));
    return {shown, toggle: key => set(key, !shown[key]), reveal: (list, name) => {
      const row = [...list.done, list.now].find(one => one && one.ids.includes(name));
      if (row) set(row.key, true);
    }};
  };

  const Row = ({row, shown, toggle, mark}) => html`<button type="button" class="sm-row" aria-expanded=${!!shown[row.key]}
    onClick=${() => toggle(row.key)}>${mark}<span class="sm-name">${row.label}</span><span class="sm-words">${row.words}</span><span class="sm-t">${
    row.time || (row.since && `since ${row.since}`)}</span></button>${(row.rounds || []).map(round => html`<div class="sm-round">${round}</div>`)}${
    shown[row.key] && html`<div class="sm-why">${row.detail}</div>`}`;

  const done = html`<span class="sm-mark" aria-hidden="true">✓</span>`;
  const dot = html`<span class="sm-dot" aria-hidden="true"></span>`;

  // list: mapRows.rows(); tone: the now row's ("waits", "run", "merged")
  const List = ({list, tone, shown, toggle}) => html`
    ${list.done.length > 0 && html`<h3 class="sm-h">Done · ${list.done.length}</h3><div class="sm-done">${
      list.done.map(row => html`<${Row} key=${row.key} row=${row} shown=${shown} toggle=${toggle} mark=${done}/>`)}</div>`}
    ${list.now && html`<h3 class=${"sm-h " + tone}>Now</h3><div class=${"sm-now " + tone}><${Row} row=${list.now} shown=${shown} toggle=${toggle}
      mark=${dot}/></div>`}
    ${list.toGo.length > 0 && html`<h3 class="sm-h">To go · ${list.toGo.length}</h3><div class="sm-go">${list.toGo.map(one =>
      html`<div class="sm-row sm-ahead"><span class="sm-ring" aria-hidden="true"></span><span class="sm-name">${one.label}</span><span class="sm-words">${one.who}</span></div>`)}</div>`}`;

  return {List, useShown};
})();
