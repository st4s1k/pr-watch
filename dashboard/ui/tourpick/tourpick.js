// ---------- the tour's way between chapters: its menu of chapters, and a chapter's last card's Next: <the next one> ----------
// The maintainer (2026-10-09): "go, queue them" to a tour in chapters. Settings' Take the tour and the app menu's Take
// the Tour open this menu (no pills: rows, as the page's other menus, index.html's .menu) in the tour's card (index.html
// #tour), amid the dimmed page, nothing lit. open(chapters, pick): the chapters with a stop to show ({id, name},
// ui/tourchapters/), pick(id) starts one; false when there is none. keys(e): ↑ ↓ Home End move between the rows.
const tourPick = (() => {
  const {html, render} = htmPreact;
  const el = id => document.getElementById(id);

  function Chapters({chapters, pick}) {
    return chapters.length ? html`<div class="menu tourpick" role="menu" aria-label="Tour chapters">
      ${chapters.map(c => html`<button role="menuitem" data-chapter=${c.id} onClick=${() => pick(c.id)}>${c.name}</button>`)}
    </div>` : null;
  }

  const draw = (box, props) => render(html`<${Chapters} ...${props}/>`, box);
  const shown = () => el("tour").classList.contains("picking");
  function open(chapters, pick) {
    el("tour").classList.add("picking");
    el("tourCard").style.left = el("tourCard").style.top = el("tourWords").style.maxHeight = "";   // where the last stop put it
    el("tourCount").textContent = "Tour";
    el("tourTitle").textContent = "Take the tour."; el("tourText").textContent = "Pick a chapter. Each one walks a part of the app.";
    draw(el("tourChapters"), {chapters, pick});
    const first = el("tourChapters").querySelector("[data-chapter]");
    if (first) first.focus();
    return !!first;
  }
  function close() { el("tour").classList.remove("picking"); draw(el("tourChapters"), {chapters: [], pick: () => {}}); }
  const keys = e => floatMenu.step(e, [...el("tourChapters").querySelectorAll("[data-chapter]")]);
  function next(name) {                                 // a chapter's last card: the next chapter's name, or null for none
    el("tourNextChapter").hidden = !name; el("tourNextChapter").textContent = name ? "Next: " + name : "";
  }

  const named = ids => ids.map(id => TOUR.find(c => c.id === id)).map(({id, name}) => ({id, name}));
  const pick = () => {};
  return Object.assign(part("tourpick", {kind: "menu", note: "The tour's menu of chapters.",
    lacks: {hover: "None. Not checked.", disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    draw, frame: "tourpick-frame", states: {
    normal: {chapters: named(["main", "mine", "panels", "settings"]), pick},
    "one chapter": {chapters: named(["main"]), pick},
  }}), {open, close, shown, keys, next});
})();
