// ---------- Health, on top of the Errors panel: the self-check's lines (/api/health, bin/setup.py health()) ----------
// Check again says what it does (the maintainer, 2026-10-06: "I press check, get no visual feedback"): "Checking…",
// the rows dim; then one line next to the heading, "Checked 15:12 · nothing changed" or "· 1 changed: Skills" (amber,
// those rows lit a few seconds), or "Check failed" (red, the rows kept). A check changed when its colour did, by id, or
// it came or went: its words carry times that move at every check. The page's esc, when and ICON.
const healthUi = (() => {
  const WORD = {green: "OK", amber: "Warning", red: "Problem"};
  const NO_ANSWER = "the dashboard did not answer", LIT_MS = 4000;
  const row = (h, lit) => {
    const word = WORD[h.level] || h.level;
    return `<div class="hline ${esc(h.level)}${lit ? " lit" : ""}" data-health="${esc(h.id)}"><span class="dot" role="img" aria-label="${word}" title="${word}"></span>`
      + `<b>${esc(h.name)}</b><span class="htext">${esc(h.text)}</span></div>`
      + (h.level !== "green" && h.fix ? `<div class="hfix"><b>Fix:</b> ${esc(h.fix)}</div>` : "");
  };
  const changed = (before, after) => {                 // the checks whose colour moved, that came, then those that went
    const was = new Map(before.map(h => [h.id, h.level])), now = new Set(after.map(h => h.id));
    return [...after.filter(h => was.get(h.id) !== h.level), ...before.filter(h => !now.has(h.id))];
  };
  const said = (at, moved) => {                         // what came of a press: [html, kind]
    const checked = `Checked ${esc(when(at))}`;
    if (!moved) return [checked, ""];                  // nothing shown before it: nothing to compare with
    return moved.length ? [`${checked} · <span class="hmoved">${moved.length} changed: ${esc(moved.map(h => h.name).join(", "))}</span>`, "moved"]
      : [`${checked} · nothing changed`, ""];
  };

  function mount({list, line, button, onChange}) {
    let shown = null, lit = new Set(), dark = 0;
    const draw = () => { list.innerHTML = shown.map(h => row(h, lit.has(h.id))).join(""); };
    const light = ids => {
      clearTimeout(dark); lit = new Set(ids);
      dark = setTimeout(() => { lit = new Set(); list.querySelectorAll(".hline.lit").forEach(e => e.classList.remove("lit")); }, LIT_MS);
    };
    const tell = (html, kind) => { line.innerHTML = html; line.className = "hsaid" + (kind ? " " + kind : ""); };
    const busy = on => {
      button.disabled = on; button.innerHTML = on ? ICON.spinner + "Checking…" : "Check again";
      list.classList.toggle("busy", on); list.setAttribute("aria-busy", String(on));
    };
    const ask = async fresh => {                       // the checks, or a throw: an answer without them is none
      const data = await api.get("/api/health", fresh ? {fresh: 1} : {});
      if (!data || !Array.isArray(data.checks)) throw new Error(NO_ANSWER);
      return data;
    };
    async function load() {                            // on its own: redrawn only when a check changed
      try {
        const data = await ask(false);
        if (!shown || JSON.stringify(data.checks) !== JSON.stringify(shown)) { shown = data.checks; draw(); onChange(); }
      } catch (failure) {
        if (!shown) list.innerHTML = '<div class="hline"><span class="htext">The dashboard did not answer.</span></div>';
      }
    }
    button.onclick = async () => {                     // Check again: gh asked again, and what came of it said
      if (button.disabled) return;
      const before = shown, focused = document.activeElement === button;   // disabled, it drops the focus
      busy(true); tell("", "");
      try {
        const data = await ask(true);
        const moved = before && changed(before, data.checks);
        shown = data.checks;
        light(moved ? moved.map(h => h.id) : []);
        draw();
        tell(...said(data.at, moved));
        onChange();                                    // what it recorded shows in the list below
      } catch (failure) {
        tell(`Check failed: ${NO_ANSWER}`, "failed");
      } finally {
        busy(false);
        if (focused) button.focus({preventScroll: true});
      }
    };
    return {load};
  }
  return {mount, changed};
})();
