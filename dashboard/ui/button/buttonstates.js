// ---------- the gallery's buttons (ui/button/button.css): every variant in both sizes, only the gallery loads them ----------
// Plain, primary, danger, stages, link, icon, ghost and the close mark (xmark, no label), normal and small, at rest, under the mouse (the .hovered class the
// stylesheet pairs with :hover) and disabled. No component is called: the look is the CSS's. dashboard/pages.py's LATER
// lists this file apart, so the page itself never carries it.
(() => {
  const variants = ["", "primary", "danger", "stages", "linkbtn", "icon", "ghost", "xmark"];
  const draw = (frame, {cls = "", off = false}) => {
    frame.style.cssText = "display: flex; flex-direction: column; gap: 10px";
    frame.innerHTML = ["", "small"].map(size => `<div style="display: flex; flex-wrap: wrap; align-items: center; gap: 8px">${variants.map(variant =>
      `<button class="${[variant, size, cls].filter(Boolean).join(" ")}" ${off ? "disabled" : ""}>${variant === "icon" ? "✎" : variant === "xmark" ? "" : variant || "plain"}</button>`).join("")}</div>`).join("");
  };
  part("button", {frame: "button-frame", draw, states: {rest: {}, hovered: {cls: "hovered"}, disabled: {off: true}}});
})();
