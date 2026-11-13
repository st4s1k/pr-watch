// ---------- the gallery's row looks (ui/rowstate/rowstate.css, ticketrows.css): static rows only the gallery loads ----------
// Every kind of list row in one state, with the class names the lists use, so the one look that sets them shows side by
// side: My PRs' card, a band's closed row, My tickets' row and its subtask, the Review queue's line. No component is
// called: the look is the CSS's. dashboard/pages.py's LATER lists this file apart, so the page itself never carries it.
(() => {
  const title = "Handle retries in the importer";
  const rows = add => [
    `<div class="band mine"><div class="card minecard ${add.card || ""}"><div class="top prow ${add.top || ""}"><button class="caret" aria-label="Open"></button>
      <div class="grow"><span class="fcaret">›</span> ${title}</div></div></div></div>`,
    `<div class="band"><div class="onerow ${add.onerow || ""}"><div class="grow"><span class="fcaret">›</span> ${title}</div></div></div>`,
    `<div class="band tickets"><div class="tkrow ${add.tkrow || ""}"><span class="tkc"></span><a class="tkey">API-12</a><div class="tkl1">${title}</div></div>
      ${add.tkrow === "open" ? `<div class="tkcard">The ticket's card</div>` : ""}</div>`,
    `<div class="band tickets"><div class="s2 ${add.s2 || ""}"><a class="tkey">API-13</a><span class="s2t">A subtask</span></div></div>`,
    `<div class="rline"><a class="item ${add.item || ""}"><div><div class="what">The Review queue</div></div></a></div>`,
  ].join("");
  // the class a state adds to each kind of row: hover on the row, picked on a ticket's, lit and opened on a card's
  part("rowstate", {kind: "row", note: "Each kind of list row: a My PRs card, a band's row, a ticket, a subtask, a queue line.",
    lacks: {disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    frame: "rowstate-frame", draw: (frame, add) => { frame.innerHTML = rows(add); },
    states: {
      normal: {}, hover: {top: "hovered", onerow: "hovered", tkrow: "hovered", s2: "hovered", item: "hovered"},
      picked: {tkrow: "chosen", s2: "chosen"}, lit: {card: "lit", tkrow: "lit"}, opened: {card: "open", tkrow: "open"},
    }});
})();
