// ---------- dropdown: our own list for a word to pick (ui/wordpick/), a box to pick in (a Settings field, a filter, a
// finding's mark), a menu (a session's name on a card) or a field to type in, never the system's (the maintainer,
// 2026-10-09: "this way we have more control and don't rely on macos"). The list is as wide as its widest choice, at
// most the window; it scrolls past about 10 rows; a screen reader reads it as a listbox. Its control keeps the focus:
// ui/dropdown/dropopen.js opens the list under it, places it and takes the keys. A picker's choices live in its
// data-choices, so markup drawn as text carries them ([{value, label, line?, word?, title?, off?, tone?}]: line the words after
// its name in the open list, title its hover words, off a row that cannot be picked, tone a colour class: amber); a typed field's come from a named list (list()), the same for every field that
// names it. esc: common.js ----------
const dropdown = (() => {
  const {html, render} = htmPreact;
  const lists = {};                                     // a typed field's choices by name: ruleAuthors, memberAuthors

  const choices = control => { try { return JSON.parse(control.dataset.choices || "[]"); } catch (e) { return []; } };
  const pairs = list => list.map(([value, label]) => ({value, label}));   // [[value, label]] as choices
  // the place in list of the choice in force: the one picked (data-chosen, as two may share a value: a repo's name),
  // else the first with the control's value; -1 none. chosen(): that choice; choose(): pick the one at that place
  function chosenAt(control, list = choices(control)) {
    const picked = Number(control.dataset.chosen);
    return list[picked] && list[picked].value === control.value ? picked : list.findIndex(c => c.value === control.value);
  }
  const chosen = control => { const list = choices(control); return list[chosenAt(control, list)]; };
  // a box shows the choice in force; a menu keeps its own words, a word its own look (wordPick.sync)
  const menu = control => control.hasAttribute("data-dd-menu");
  function shows(control) {
    if (control.classList.contains("ddbox") && !menu(control)) control.textContent = (chosen(control) || {label: ""}).label;
  }
  function choose(control, at) { control.value = choices(control)[at].value; control.dataset.chosen = at; shows(control); }
  function set(control, value) { control.value = value; delete control.dataset.chosen; shows(control); }   // the page's own change
  function setChoices(control, list) {                  // and an open list shows them (dropopen.js hears "choices")
    control.dataset.choices = JSON.stringify(list);
    shows(control);
    control.dispatchEvent(new Event("choices"));
  }

  // a picker's attributes (a button: its value is the choice in force; tabindex, as the app's WebKit skips a button on
  // Tab), as props for Preact or as markup; a typed field's (an input)
  const COMBO = {role: "combobox", "aria-haspopup": "listbox", "aria-expanded": "false"};
  const props = list => Object.assign({}, COMBO, {tabindex: "0", "data-dd": "", "data-choices": JSON.stringify(list)});
  const markup = attrs => Object.entries(attrs).map(([name, value]) => ` ${name}="${esc(value)}"`).join("");
  const picker = list => markup(props(list));
  const typed = name => markup(Object.assign({}, COMBO, {"aria-autocomplete": "list", "data-dd-list": name, autocomplete: "off"}));
  function list(name, values) { lists[name] = values.map(value => ({value, label: value})); }
  const listed = control => control.matches("[data-dd-list]") ? lists[control.dataset.ddList] || [] : choices(control);

  // a box: the choice in force (else the first) and a chevron; attrs: its own (id, data-…, aria-label); look: "plain"
  // (no fill, as a card's moves), "mark" (a finding's), else a field's; and a place's own class (a time field's tpick)
  const opening = (look, value) => `<button type="button" class="ddbox${look ? " " + look : ""}" value="${esc(value)}"`;
  function box(list, value, attrs = "", look = "") {
    const now = list.find(c => c.value === value) || list[0] || {value: "", label: ""};
    return `${opening(look, now.value)}${picker(list)} ${attrs}>${esc(now.label)}</button>`;
  }

  // a list drawn again (a filter's sources): the choice in force stays while it is there, else the first. The control
  // becomes a picker at its first fill (a filter written in a page's markup); filter(): "All" first, then [[value, label]]
  function refill(control, list) {
    const text = JSON.stringify(list);
    if (control.dataset.choices === text) return;
    if (!control.hasAttribute("data-dd")) Object.entries(props(list)).forEach(([name, value]) => control.setAttribute(name, value));
    if (!list.some(c => c.value === control.value)) control.value = (list[0] || {value: ""}).value;
    delete control.dataset.chosen;
    setChoices(control, list);
  }
  const filter = (control, options) => refill(control, [{value: "", label: "All"}, ...pairs(options)]);

  // the choices whose label holds what was typed, in any case
  function narrow(all, text) {
    const said = text.trim().toLowerCase();
    return said ? all.filter(c => c.label.toLowerCase().includes(said)) : all;
  }

  // shown: the choices the list shows; at: the lit row (-1: none); now: the choice in force, one of shown (none for a
  // typed field or a menu); said: what was typed, for "No match"; onPick(choice), onHover(index). A press never takes
  // the focus
  function DropList({id, label, shown, at, now, said, onPick, onHover}) {
    const look = (c, i) => [i === at ? "at" : "", c === now ? "now" : "", c.off ? "off" : "", c.tone || ""].filter(Boolean).join(" ") || undefined;
    return html`<div class="dd" id=${id} role="listbox" aria-label=${label} onMouseDown=${e => e.preventDefault()}>
      ${shown.length ? shown.map((c, i) => html`<div role="option" id=${`${id}-${i}`} key=${i} class=${look(c, i)} title=${c.title}
          aria-selected=${i === at ? "true" : "false"} aria-disabled=${c.off ? "true" : undefined} onClick=${() => onPick(c)}
          onMouseMove=${() => i !== at && onHover(i)}>${c.label}${c.line ? html`<span class="dd-line"> · ${c.line}</span>` : ""}</div>`)
        : html`<div class="dd-none">No match for “${said}”</div>`}</div>`;
  }

  const LEVELS = pairs([["", "default (Full review)"], ["full", "Full review"], ["comments", "Comments only"], ["none", "Not reviewed"]]);
  const LOGINS = ["ana-lee", "backend-release-owners", "bo-reid", "dan-moss", "dora-ivy", "eli-park", "fay-wu", "mia-kos",
    "nico-ray", "sam-oak", "tia-park", "zoe-hart"].map(value => ({value, label: value}));
  const SESSIONS = [{value: "s7", label: "API-7-web", title: "Its branch: main"}, {value: "", label: "No other Claude session of yours runs", off: true}];
  const MARKS = pairs([["", "Open"], ["fixed", "Fixed"], ["wontfix", "Won't fix"]]);
  const BOXES = `<div class="field"><div>${box(LEVELS, "comments", 'aria-label="A field"')}</div></div>`   // each look, closed
    + `<p class="errbar">Severity ${box(pairs([["", "All"], ["error", "Error"]]), "", 'aria-label="A filter"')}</p>`
    + `<p class="finding"><span class="fside">${box(MARKS, "fixed", 'aria-label="A mark"', "mark")}</span></p>`
    + `<p>${opening("plain", "")}${picker(SESSIONS)} data-dd-menu aria-label="A menu">API-12</button> is on it</p>`;   // a menu: a session's name (ui/telling/)
  const draw = (el, {shown, at, now = null, said = "", boxes = false, hover = false}) => {
    if (!boxes) return render(html`<${DropList} id=${"ddState"} label="A choice" shown=${shown} at=${at} now=${now} said=${said} onPick=${() => {}}
      onHover=${() => {}}/>`, el);
    el.innerHTML = BOXES;
    if (hover) showHover(el, ".ddbox");
  };
  return Object.assign(part("dropdown", {kind: "menu", note: "A list to pick a word in, a box and a menu.",
    lacks: {disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    draw, frame: "dd-frame", states: {
    normal: {shown: LEVELS, at: 2, now: LEVELS[2]},
    hover: {boxes: true, hover: true},   // the box with the pointer on it: its first
    "typed: the list narrows": {shown: narrow(LOGINS, "park"), at: 0, said: "park"},
    "more than 10: it scrolls": {shown: LOGINS, at: -1},
    "no match": {shown: [], at: -1, said: "xyz"},
    "a menu: a row to hover, one that cannot be picked": {shown: SESSIONS, at: 0},
    "the boxes, closed: a field, a filter, a mark, a menu": {boxes: true},
  }}), {DropList, choices, pairs, chosenAt, chosen, choose, set, setChoices, menu, props, picker, typed, list, listed, box,
    filter, narrow});
})();
