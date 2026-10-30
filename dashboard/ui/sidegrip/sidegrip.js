// ---------- the handle in the gap between the cards and the side column (ui.json's sideWidth, like the theme) ----------
// Whatever the side column shows, one handle resizes it: drag from 320 px to half the grid, double-click for 400 px, the arrow keys move it
// 16 px. The width is :root's --side-w (shell.css clamps it to the same limits), kept by pr-watch with the theme (theme.js), so it is there
// before the page paints. Not kept, the width and the 1100 px rule stay as they were.
const sideGrip = (() => {
  const MIN = 320, FALLBACK = 400, STEP = 16, root = document.documentElement;

  function show(px) {                                    // the width now; a page with no handle yet only gets the variable
    root.style.setProperty("--side-w", px + "px"); root.setAttribute("data-side-sized", "");
  }
  const kept = UI_SAVED && /^\d{1,4}$/.test(UI_SAVED.sideWidth) ? +UI_SAVED.sideWidth : 0;
  if (kept) show(kept);

  function start(grid, handle) {                         // grid: the .grid; handle: its .sidegrip
    const gap = () => Number.parseFloat(getComputedStyle(grid).columnGap) || 0;
    const tracks = () => getComputedStyle(grid).gridTemplateColumns.split(" ").map(Number.parseFloat);   // the column widths now, what shows in the side's place
    const width = () => { const t = tracks(); return t.length > 1 ? t[t.length - 1] : 0; };
    const max = () => Math.max(MIN, Math.floor(grid.clientWidth / 2));
    const clamp = px => Math.min(max(), Math.max(MIN, Math.round(px)));

    function place() {                                   // in the middle of the gap, from the tabs row down; none while there is no side column
      handle.hidden = !width();
      if (handle.hidden) return;
      const tabs = grid.querySelector(".tabrow");
      handle.style.top = (tabs ? tabs.offsetTop : 0) + "px";
      handle.style.left = (grid.clientWidth - width() - gap() / 2 - handle.offsetWidth / 2) + "px";
      handle.setAttribute("aria-valuenow", String(Math.round(width())));
      handle.setAttribute("aria-valuemin", String(MIN)); handle.setAttribute("aria-valuemax", String(max()));
    }
    function set(px, keep) {
      show(clamp(px)); place();
      if (keep) void themeKeep({sideWidth: String(clamp(px))});
    }

    handle.addEventListener("pointerdown", e => {
      e.preventDefault(); handle.setPointerCapture(e.pointerId); handle.classList.add("drag");
      let wanted = width();
      const move = ev => { wanted = grid.getBoundingClientRect().right - ev.clientX - gap() / 2; set(wanted, false); };
      const ENDS = ["pointerup", "pointercancel", "lostpointercapture"];   // a release outside the window ends the drag too
      const end = () => {
        handle.classList.remove("drag");
        handle.removeEventListener("pointermove", move); window.removeEventListener("blur", end);
        for (const name of ENDS) handle.removeEventListener(name, end);
        set(wanted, true);
      };
      handle.addEventListener("pointermove", move); window.addEventListener("blur", end);
      for (const name of ENDS) handle.addEventListener(name, end);
    });
    handle.addEventListener("dblclick", () => set(FALLBACK, true));
    handle.addEventListener("keydown", e => {
      const move = {ArrowLeft: STEP, ArrowRight: -STEP}[e.key];
      if (!move) return;
      e.preventDefault(); set(width() + move, true);
    });
    new ResizeObserver(place).observe(grid);
    new MutationObserver(place).observe(grid, {attributes: true, attributeFilter: ["class"]});   // wide, chatting
    place();
  }

  return {start};
})();
