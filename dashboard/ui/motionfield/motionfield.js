// ---------- Settings' Reduce animations: one switch under the Theme ----------
// A look kept by pr-watch in ui.json beside the theme (theme.js), not a setting: it makes no Save. Not set, it is macOS's
// Reduce motion; the switch, On or Off, wins over it. Plain functions, drawn into the field made once (index.html mounts it).
const motionField = (() => {
  const el = document.createElement("div");
  el.className = "field swf"; el.id = "motionField";
  el.innerHTML = `<label class="name" for="motionOn">Reduce animations</label>
    <div><label class="switch small"><input type="checkbox" id="motionOn"><span class="track"></span></label></div>
    <div class="help">Stops the pulsing, sweeping and spinning on every page. Not set: follows macOS's Reduce motion.</div>`;
  const input = el.querySelector("#motionOn");

  function draw() { input.checked = motionReduced(); }

  input.addEventListener("change", () => {
    const reduce = input.checked;
    void setMotion(reduce).then(ok => {                      // not kept: this page stays on it, the others keep theirs
      if (ok || motionReduced() !== reduce) return;     // (a later choice has the say)
      motionPickedAt = Infinity;
      toast(`Reduce animations ${reduce ? "on" : "off"} on this page only: pr-watch could not keep it`, true);
    });
  });
  document.addEventListener("motionchange", draw);      // macOS switched Reduce motion while it is not set

  return {el, draw};
})();
