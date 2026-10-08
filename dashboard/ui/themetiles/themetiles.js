// ---------- Settings' Theme: one row of family tiles, and under it one Mode control for the chosen family ----------
// A tile is the family's swatch (split Light | Dark when it has both: themeMenu's) and its name, which wraps, never cut.
// Mode: Light · Dark · Auto, the ones the family lacks greyed with why ("Cosmic is dark only"); Auto says what it shows.
// Another family keeps the mode in force when it has it, else takes its first.
const themeTiles = (() => {
  const {html, render} = htmPreact;

  const pickFamily = (family, mode) => themeIn(family, mode) || themeIn(family, themeModes(family)[0].id);
  const only = family => `${family.name} is ${themeModes(family.id)[0].name.toLowerCase()} only`;   // a family of one mode
  const note = (family, current) => themeModes(family.id).length === 1 ? only(family)
    : themeById(current).mode === "auto" ? themeHow(current) : "";

  // current: the theme chosen (its id); onPick(id)
  function ThemeTiles({current: chosen, onPick}) {
    const current = themeKnown(chosen) ? chosen : "auto", family = themeFamilyOf(current), mode = themeById(current).mode;
    return html`<div class="tt-tiles" role="radiogroup" aria-label="Theme">${THEME_FAMILIES.map(f => html`<label key=${f.id}
        class=${"tt-tile" + (f.id === family.id ? " on" : "")} title=${f.hint}>
        <input type="radio" name="themefamily" value=${f.id} checked=${f.id === family.id} onChange=${() => onPick(pickFamily(f.id, mode))}/>
        ${themeMenu.swatch(f)}<span class="tt-name">${f.name}</span></label>`)}</div>
      <div class="tt-mode"><span class="tt-label" id="themeModeLabel">Mode</span>
        <span class="tseg" role="radiogroup" aria-labelledby="themeModeLabel" aria-describedby="themeModeNote">${THEME_MODES.map(m => {
          const id = themeIn(family.id, m.id);
          return html`<label key=${m.id} class=${id === current ? "on" : id ? undefined : "off"} title=${id ? themeHow(id) : only(family)}>
            <input type="radio" name="thememode" value=${m.id} checked=${id === current} disabled=${!id} onChange=${() => id && onPick(id)}/>${m.name}</label>`;
        })}</span>
        <span class="tt-note" id="themeModeNote">${note(family, current)}</span></div>`;
  }

  const draw = (el, {current, onPick = () => {}}) => render(html`<${ThemeTiles} current=${current} onPick=${onPick}/>`, el);

  return part("themetiles", {draw, frame: "panel tt-frame", states: {
    "Spring · Auto": {current: "springauto"},
    "GitHub Dark": {current: "githubdark"},
    "a dark-only theme": {current: "cosmic"},
  }});
})();
