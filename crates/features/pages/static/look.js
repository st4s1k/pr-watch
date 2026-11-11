// Settings' Theme and Reduce animations as the old page had them (ui/themetiles/): one tile for each family, and under
// them Mode (Light, Dark, Auto; the ones a family lacks greyed with why). A pick applies at once, with no Save, and is
// kept with the app (POST /api/ui), so the dashboard and the phone follow. Another family keeps the mode in force when
// it has it, else takes its first. An Auto paints its family's Light by day and Dark by night, as macOS is set.
(() => {
  const tiles = [...document.querySelectorAll(".tt-tile")];
  const token = () => document.querySelector("[data-token]")?.dataset.token ?? "";
  const NOT_KEPT = "Not kept. PR Watch did not answer, so pick it again.";
  // Keeps the look, and says in the field's red line (#e-ui_<field>) when PR Watch did not keep it: a reload would
  // bring the old look back. A kept pick empties the line.
  const keep = (keys, field) => {
    const say = (text) => { const line = document.getElementById(`e-ui_${field}`); if (line) line.textContent = text; };
    return fetch(`/api/ui?t=${token()}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(keys) })
      .then((answer) => say(answer.ok ? "" : NOT_KEPT), () => say(NOT_KEPT));
  };
  const media = (query) => { try { return matchMedia(query).matches; } catch (e) { return false; } };

  const motion = document.querySelector('input[data-look="motion"]');
  // nothing kept: the pages follow Reduce motion in macOS, and the box shows it
  if (motion && "unset" in motion.dataset && media("(prefers-reduced-motion: reduce)")) motion.checked = true;
  if (motion) motion.addEventListener("change", () => {
    document.documentElement.dataset.motion = motion.checked ? "reduce" : "full";
    void keep({ motion: motion.checked ? "reduce" : "full" }, "motion");
  });

  const box = document.querySelector(".tt-tiles");
  if (!box) return;
  const modes = (tile) => JSON.parse(tile.dataset.modes);
  const modeOf = (tile, id) => Object.keys(modes(tile)).find((mode) => modes(tile)[mode].id === id);
  const familyOf = (id) => tiles.find((tile) => modeOf(tile, id));
  let current = box.dataset.current;

  const dark = () => media("(prefers-color-scheme: dark)");
  const apply = (id) => {
    const tile = familyOf(id), all = modes(tile);
    document.documentElement.dataset.theme = modeOf(tile, id) === "auto" ? (dark() ? all.dark : all.light).id : id;
  };

  const show = (id) => {
    const tile = familyOf(id), all = modes(tile), mode = modeOf(tile, id);
    tiles.forEach((one) => { one.classList.toggle("on", one === tile); one.querySelector("input").checked = one === tile; });
    document.querySelectorAll(".tseg label").forEach((label) => {
      const entry = all[label.dataset.mode], input = label.querySelector("input");
      label.className = entry && entry.id === id ? "on" : entry ? "" : "off";
      input.checked = !!entry && entry.id === id;
      input.disabled = !entry;
      label.title = entry ? entry.how : tile.dataset.only;
    });
    document.querySelector(".tt-note").textContent = Object.keys(all).length === 1 ? tile.dataset.only : mode === "auto" ? all.auto.how : "";
  };
  const choose = (id) => { current = id; show(id); apply(id); void keep({ theme: id }, "theme"); };

  box.addEventListener("change", (e) => {
    const tile = e.target.closest(".tt-tile");
    if (!tile) return;
    const all = modes(tile), mode = modeOf(familyOf(current), current);
    choose((all[mode] || all[Object.keys(all)[0]]).id);
  });
  document.querySelector(".tseg")?.addEventListener("change", (e) => {
    const entry = modes(familyOf(current))[e.target.value];
    if (entry) choose(entry.id);
  });
  try { matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => apply(current)); } catch (e) { /* no media queries */ }
  apply(current);
})();
