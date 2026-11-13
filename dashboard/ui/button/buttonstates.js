// ---------- the gallery's buttons (ui/button/button.css): one part per job, only the gallery loads them ----------
// A job is a look (a class, in a size) that stands for one thing: Main box, Blue word, Red, Small box, Icon, Close mark.
// Each draws normal, hover (the .hovered class the stylesheet pairs with :hover), disabled and busy as the app builds
// them; a state it cannot have says why. No component is called: the look is the CSS's. dashboard/pages.py's LATER lists
// this file apart, so the page itself never carries it.
(() => {
  const mark = (cls, s) => [cls, s.cls].filter(Boolean).join(" ");
  // a box says "…" while it waits; a word says what it does ("Queuing…")
  const box = (cls, label) => s => `<button class="${mark(cls, s)}" ${s.off || s.busy ? "disabled" : ""}>${s.busy ? "…" : label}</button>`;
  const word = (cls, label, doing) => s => `<button class="${mark(cls, s)}" ${s.off || s.busy ? "disabled" : ""}>${s.busy ? doing : label}</button>`;
  const inBar = draw => s => `<span class="cardbar"><span class="acts">${draw(s)}</span></span>`;   // a card bar's word: 400, not 550
  const both = (...draws) => s => draws.map(draw => draw(s)).join("");
  const icon = (cls, label) => s => `<button class="${mark(cls, s)}" aria-label="${label}" ${s.off ? "disabled" : ""}>${label === "Close" ? "" : "✎"}</button>`;
  const frame = "button-frame";

  part("button-main", {kind: "button", note: "primary, in two sizes",
    draw: (el, s) => { el.innerHTML = both(box("primary", "New ticket"), box("small primary", "Start"))(s); }, frame,
    states: {normal: {}, hover: {cls: "hovered"}, disabled: {off: true}, busy: {busy: true}},
    lacks: {error: "None. A refused press says why on its row's line."}});
  part("button-word", {kind: "button", note: "linkbtn: 550 alone, 400 in a card's bar",
    draw: (el, s) => { el.innerHTML = both(word("linkbtn", "Export", "Exporting…"), inBar(word("linkbtn", "Review now", "Queuing…")))(s); }, frame,
    states: {normal: {}, hover: {cls: "hovered"}, disabled: {off: true}, busy: {busy: true}},
    lacks: {error: "None. Where the reason shows: not checked."}});
  part("button-red", {kind: "button", note: "danger box, the bar's red word",
    draw: (el, s) => { el.innerHTML = both(box("small danger", "Stop"), inBar(word("linkbtn stop", "Stop", "Stopping…")))(s); }, frame,
    states: {normal: {}, hover: {cls: "hovered"}, disabled: {off: true}, busy: {busy: true}},
    lacks: {error: "None. Where the reason shows: not checked."}});
  part("button-small", {kind: "button", note: "small, in a dialog's foot",
    draw: (el, s) => { el.innerHTML = box("small", "Cancel")(s); }, frame,
    states: {normal: {}, hover: {cls: "hovered"}, disabled: {off: true}, busy: {busy: true}},
    lacks: {error: "None. Where the reason shows: not checked."}});
  part("button-icon", {kind: "button", note: "icon",
    draw: (el, s) => { el.innerHTML = icon("icon", "Edit")(s); }, frame,
    states: {normal: {}, hover: {cls: "hovered"}, disabled: {off: true}},
    lacks: {busy: "None. Whether one ever waits: not checked.", error: "None. Not checked."}});
  part("button-close", {kind: "button", note: "xmark",
    draw: (el, s) => { el.innerHTML = icon("xmark", "Close")(s); }, frame,
    states: {normal: {}, hover: {cls: "hovered"}, disabled: {off: true}},
    lacks: {busy: "None. It closes at once.", error: "None. Closing cannot fail."}});
  // two looks no job names yet: drawn under their class names
  part("button-stages", {kind: "button", note: "stages: no job named",
    draw: (el, s) => { el.innerHTML = box("stages", "Stages")(s); }, frame,
    states: {normal: {}, hover: {cls: "hovered"}, disabled: {off: true}},
    lacks: {busy: "None. Not checked.", error: "None. Not checked."}});
  part("button-ghost", {kind: "button", note: "ghost: no job named",
    draw: (el, s) => { el.innerHTML = box("ghost", "ghost")(s); }, frame,
    states: {normal: {}, hover: {cls: "hovered"}, disabled: {off: true}},
    lacks: {busy: "None. Not checked.", error: "None. Not checked."}});
})();
