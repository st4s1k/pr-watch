// ---------- the state map's diagram, lit for one PR (ui/statemap/, specs/state-map.md "The picture") ----------
// light(svg, map, tone) adds classes only to the ticket's picture (bin/tickets/statedraw's, inlined without its style,
// each box a g.b[data-state="<part>:<state>"], each arrow a path.e[data-part][data-moves="a>b;c>b"]): a done box mb-d with
// a ✓, the now box mb-now with "now" (tone: waits is amber, run blue), a box still to go mb-go, every other box mb-off;
// an arrow the PR took me-d, one on the way to go me-go, every other me-off (its words with it). ui/statemap/mapdiagram.css
// colours them. say(map, box, view) is the line a hovered box gives; crop(svg, what) shows the picture from a part down.
const mapLit = (() => {
  const NS = "http://www.w3.org/2000/svg", FRAME = {x: 0, w: 1090, all: 1570, step: 285, pr: 570, prEnd: 1310};   // statelayout.SIZE and its parts' tops
  const id = (part, state) => `${part}:${state}`;
  const route = map => [map.now, ...map.toGo].filter(Boolean);
  const tag = (g, cls, words) => {                      // a small word in a box's top right corner
    const rect = g.querySelector("rect"), text = document.createElementNS(NS, "text");
    text.setAttribute("class", cls); text.setAttribute("x", +rect.getAttribute("x") + +rect.getAttribute("width") - 8);
    text.setAttribute("y", +rect.getAttribute("y") + 15); text.setAttribute("text-anchor", "end"); text.textContent = words;
    g.append(text);
  };
  const mark = (el, name) => { el.classList.remove("mb-d", "mb-now", "mb-go", "mb-off", "waits", "run"); el.classList.add(...name.split(" ")); };

  function light(svg, map, tone) {
    const done = new Set(map.done.map(row => id(row.table, row.state))), now = map.now && id(map.now.part, map.now.state);
    const way = route(map), ahead = new Set(way.slice(1).map(row => id(row.part, row.state)));
    const goes = new Set(way.slice(1).map((row, i) => `${row.part}:${way[i].state}>${row.state}`));   // an arrow of the way still to go
    const took = new Set(map.taken);
    svg.querySelectorAll(".sm-badge, .sm-nowtag").forEach(el => el.remove());
    svg.querySelectorAll("g.b[data-state]").forEach(g => {
      const name = g.dataset.state;
      if (name === now) { mark(g, `mb-now ${tone}`); tag(g, "sm-nowtag", "now"); }
      else if (done.has(name)) { mark(g, "mb-d"); tag(g, "sm-badge", "✓"); }
      else mark(g, ahead.has(name) ? "mb-go" : "mb-off");
    });
    svg.querySelectorAll("path.e[data-moves]").forEach(path => {
      const moves = path.dataset.moves.split(";").map(move => `${path.dataset.part}:${move}`);
      const kind = moves.some(move => took.has(move)) ? "d" : moves.some(move => goes.has(move)) ? "go" : "off";
      path.setAttribute("class", `e me-${kind}`);
      const words = path.nextElementSibling;
      if (words && words.classList.contains("lbl")) words.setAttribute("class", `lbl ml-${kind}`);
    });
  }

  // what a hovered box says: its kept move when done, "next, after <state>" to go, else its owner and notes
  function say(map, box, view) {
    const name = box.dataset.state, row = map.done.find(one => id(one.table, one.state) === name);
    const way = route(map), at = way.findIndex(one => id(one.part, one.state) === name);
    if (map.now && at === 0) return ["now", map.now.since && `since ${view.when(map.now.since)}`, map.now.words].filter(Boolean).join(" · ");
    if (row) return [view.when(row.last), row.by, row.why, row.count > 1 && `${row.count} times`].filter(Boolean).join(" · ");
    if (at > 0) return `next, after ${way[at - 1].label}`;
    return [...box.querySelectorAll("text:not(.sm-badge):not(.sm-nowtag)")].slice(1).map(text => text.textContent).join(" · ") || "not on its way";
  }

  // what of the picture shows: all, from the ticket's steps ("step", the story's session folded), or the PR's frame alone ("pr")
  function crop(svg, what) {
    const top = what === "all" ? 0 : FRAME[what], end = what === "pr" ? FRAME.prEnd : FRAME.all;
    svg.setAttribute("viewBox", `${FRAME.x} ${top} ${FRAME.w} ${end - top}`);
  }
  return {light, say, crop, id};
})();
