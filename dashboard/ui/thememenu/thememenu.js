// ---------- the header's theme menu: one row per family (its swatch, name and hint), its Light · Dark · Auto on the row ----------
// Only the modes a family has. A mode is a menu item (role menuitemradio, data-theme-pick: its theme): the menu stays
// open on a pick, the picked one keeps the focus, and the keys work as in a menu: ← → along the items, ↑ ↓ to the row
// above or below (the same mode when it has it), Home and End. The swatch is the family's: split Light | Dark when it
// has both.
const themeMenu = (() => {
  const {html, render} = htmPreact;

  const swatch = family => html`<span class="tsw" aria-hidden="true">${["light", "dark"].map(mode => themeIn(family.id, mode))
    .filter(Boolean).map(id => html`<i key=${id} style=${`background: var(--sw-${id})`}></i>`)}</span>`;

  // current: the theme chosen (its id); onPick(id)
  function ThemeMenu({current, onPick}) {
    const on = themeFamilyOf(current).id;
    return THEME_FAMILIES.map(f => html`<div key=${f.id} class=${"tm-row" + (f.id === on ? " on" : "")} role="group" aria-labelledby=${"tm-" + f.id}>
      ${swatch(f)}<span class="tm-tx"><b id=${"tm-" + f.id}>${f.name}</b><span class="hint">${f.hint}</span></span>
      <span class="tseg">${themeModes(f.id).map(m => {
        const id = themeIn(f.id, m.id);
        return html`<button key=${m.id} role="menuitemradio" tabindex="-1" class=${id === current ? "on" : undefined} data-theme-pick=${id}
          data-mode=${m.id} aria-checked=${String(id === current)} title=${themeHow(id)}
          onClick=${e => { onPick(id); e.currentTarget.focus(); }}>${m.name}</button>`;
      })}</span></div>`);
  }

  function keys(e) {                                    // the arrows over the items, never the names; true: handled
    const menu = e.currentTarget, items = [...menu.querySelectorAll("[role=menuitemradio]")], at = items.indexOf(document.activeElement);
    const rows = [...menu.querySelectorAll("[role=group]")], row = rows.findIndex(r => r.contains(document.activeElement));
    const nextRow = by => {                             // the row above or below, round the ends: the same mode, else its first
      const items = [...rows[(row + by + rows.length) % rows.length].querySelectorAll("[role=menuitemradio]")];
      return items.find(b => b.dataset.mode === (document.activeElement.dataset || {}).mode) || items[0];
    };
    const go = {ArrowRight: () => items[(at + 1) % items.length], ArrowLeft: () => items[(Math.max(at, 0) - 1 + items.length) % items.length],
      ArrowDown: () => row < 0 ? items[0] : nextRow(1), ArrowUp: () => row < 0 ? items[items.length - 1] : nextRow(-1),
      Home: () => items[0], End: () => items[items.length - 1]}[e.key];
    if (!go) return false;
    e.preventDefault(); go().focus();
    return true;
  }

  const draw = (el, {current, onPick = () => {}, hover}) => {
    render(html`<${ThemeMenu} current=${current} onPick=${onPick}/>`, el);
    if (hover) showHover(el, ".tseg > button:not(.on)");
  };

  return Object.assign(part("thememenu", {kind: "menu", note: "The header's theme menu.",
    lacks: {disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    draw, frame: "panel tm-frame", states: {
    normal: {current: "auto"},
    hover: {current: "auto", hover: true},
    "Spring Night": {current: "springnight"},
    "a dark-only theme": {current: "cosmic"},
  }}), {swatch, keys});
})();
