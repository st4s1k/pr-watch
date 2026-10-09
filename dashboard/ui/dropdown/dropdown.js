// ---------- dropdown: our own list for a word to pick (ui/wordpick/) or a field to type in, never the system's (the
// maintainer, 2026-10-09: "this way we have more control and don't rely on macos"). The list is as wide as its widest
// choice, at most the window; it scrolls past about 10 rows; a screen reader reads it as a listbox. Its control keeps
// the focus: ui/dropdown/dropopen.js opens the list under it, places it and takes the keys. A picker's choices live
// in its data-choices, so markup drawn as text carries them ([{value, label, word?, …}]); a typed field's come from a
// named list (list()), the same for every field that names it. esc: common.js ----------
const dropdown = (() => {
  const {html, render} = htmPreact;
  const lists = {};                                     // a typed field's choices by name: ruleAuthors, memberAuthors

  const choices = control => { try { return JSON.parse(control.dataset.choices || "[]"); } catch (e) { return []; } };
  // the place in list of the choice in force: the one picked (data-chosen, as two may share a value: a repo's name),
  // else the first with the control's value; -1 none. chosen(): that choice; choose(): pick the one at that place
  function chosenAt(control, list = choices(control)) {
    const picked = Number(control.dataset.chosen);
    return list[picked] && list[picked].value === control.value ? picked : list.findIndex(c => c.value === control.value);
  }
  const chosen = control => { const list = choices(control); return list[chosenAt(control, list)]; };
  function choose(control, at) { control.value = choices(control)[at].value; control.dataset.chosen = at; }
  function setChoices(control, list) {                  // and an open list shows them (dropopen.js hears "choices")
    control.dataset.choices = JSON.stringify(list);
    control.dispatchEvent(new Event("choices"));
  }

  // a picker's attributes (a button: its value is the choice in force; tabindex, as the app's WebKit skips a button on
  // Tab) and a typed field's (an input)
  const COMBO = ' role="combobox" aria-haspopup="listbox" aria-expanded="false"';
  const picker = list => `${COMBO} tabindex="0" data-dd data-choices="${esc(JSON.stringify(list))}"`;
  const typed = name => `${COMBO} aria-autocomplete="list" data-dd-list="${esc(name)}" autocomplete="off"`;
  function list(name, values) { lists[name] = values.map(value => ({value, label: value})); }
  const listed = control => control.matches("[data-dd-list]") ? lists[control.dataset.ddList] || [] : choices(control);

  // the choices whose label holds what was typed, in any case
  function narrow(all, text) {
    const said = text.trim().toLowerCase();
    return said ? all.filter(c => c.label.toLowerCase().includes(said)) : all;
  }

  // shown: the choices the list shows; at: the lit row (-1: none); now: the choice in force, one of shown (none for a
  // typed field); said: what was typed, for "No match"; onPick(choice), onHover(index). A press never takes the focus
  function DropList({id, label, shown, at, now, said, onPick, onHover}) {
    const look = (c, i) => [i === at ? "at" : "", c === now ? "now" : ""].filter(Boolean).join(" ") || undefined;
    return html`<div class="dd" id=${id} role="listbox" aria-label=${label} onMouseDown=${e => e.preventDefault()}>
      ${shown.length ? shown.map((c, i) => html`<div role="option" id=${`${id}-${i}`} key=${i} class=${look(c, i)}
          aria-selected=${i === at ? "true" : "false"} onClick=${() => onPick(c)} onMouseMove=${() => i !== at && onHover(i)}>${c.label}</div>`)
        : html`<div class="dd-none">No match for “${said}”</div>`}</div>`;
  }

  const LEVELS = [["", "default (Full review)"], ["full", "Full review"], ["comments", "Comments only"], ["none", "Not reviewed"]]
    .map(([value, label]) => ({value, label}));
  const LOGINS = ["ana-lee", "backend-release-owners", "bo-reid", "dan-moss", "dora-ivy", "eli-park", "fay-wu", "mia-kos",
    "nico-ray", "sam-oak", "tia-park", "zoe-hart"].map(value => ({value, label: value}));
  const draw = (el, {shown, at, now = null, said = ""}) => render(html`<${DropList} id=${"ddState"} label="A choice" shown=${shown}
    at=${at} now=${now} said=${said} onPick=${() => {}} onHover=${() => {}}/>`, el);
  return Object.assign(part("dropdown", {draw, frame: "dd-frame", states: {
    "a word's choices, the one in force lit": {shown: LEVELS, at: 2, now: LEVELS[2]},
    "typed: the list narrows": {shown: narrow(LOGINS, "park"), at: 0, said: "park"},
    "more than 10: it scrolls": {shown: LOGINS, at: -1},
    "no match": {shown: [], at: -1, said: "xyz"},
  }}), {DropList, choices, chosenAt, chosen, choose, setChoices, picker, typed, list, listed, narrow});
})();
