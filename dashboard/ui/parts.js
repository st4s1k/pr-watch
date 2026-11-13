// ---------- parts: every component by name, with its kind and states for the catalogue (GET /gallery) ----------
// part(name, {kind, note, control, draw, frame, states, lacks}): draw renders the component into el; frame is the class of
// the box it sits in on the page; kind is one of button, row, card, bar, dialog, menu, fold, other (written as a literal
// `kind: "row"`, first in the settings); note is the grey line under its name. A control (a button, row, menu or fold, or
// `control: true` for a switch or a field) has the five states normal, hover, disabled, busy, error: each a fixture in
// `states` (`normal: {…}`) or a reason in `lacks` (`busy: "None. It closes at once."`; `"None. Not checked."` when not
// looked at yet), never a guess. Its other states ("a long name", "no PR") follow the five. Hover is the fixture with the
// .hovered class that the CSS pairs with :hover. `mod gallery` in crates/prw/tests/testsuite/chrome.rs holds every part to this (a part whose own CSS has a :hover has a hover to draw).
const parts = {};
function part(name, spec) { parts[name] = spec; return spec; }
// later(name): a plugin's parts (pages.py's LATER), fetched the first time they show: GET /api/later once; a failed read is tried again. The page's api.
const loaded = {};
const later = name => loaded[name] || (loaded[name] = api.get("/api/later", {name}).then(({css, js}) => {
  if (!js) throw new Error("no part");
  const style = document.createElement("style"); style.textContent = css; document.head.append(style);
  const script = document.createElement("script"); script.textContent = js; document.head.append(script);
}).catch(failure => { delete loaded[name]; throw failure; }));
// showHover(el, selector): the .hovered class on the first element under el that selector finds. A part's hover state draws it, as
// the CSS pairs :hover with .hovered (button.css, rowstate.css and the others).
const showHover = (el, selector) => { const hit = el.querySelector(selector); if (hit) hit.classList.add("hovered"); };
