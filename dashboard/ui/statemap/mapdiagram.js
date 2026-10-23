// ---------- "Where it is": the diagram beside the list (ui/statemap/, specs/state-map.md "The picture") ----------
// Diagram draws one part of the picture, the PR's by default (GET /api/map/diagram?part=pr, read once: its class rules scoped
// under .smap svg, and the picture without a style), lights this PR's way through it (ui/statemap/maplit.js), or a ticket's
// steps ("step") with a story's subtasks on the boxes they are in, or a reviewed PR's ("review"). It is scaled to
// its pane, never cropped or scrolled. Hover a box: the legend line says its when, by and why; a click picks its row in the
// list. Under 560 px the picture sits in "› The diagram", a fold whose frame scrolls sideways, never the page.
const mapDiagram = (() => {
  const {html, useState, useEffect, useRef} = htmPreact;
  const asked = {};                                     // each part's picture, read once
  const picture = part => asked[part] || (asked[part] = api.get(part === "review" ? "/api/map/review/diagram" : "/api/map/diagram", {part}).then(a => a.ok ? `<style>@layer components { ${a.css} }</style>${a.svg}` : "").catch(() => { delete asked[part]; return ""; }));

  const Legend = ({tip}) => html`<div class="sm-legend"><span><b class="sm-lok">✓</b> done</span><span><i class="sm-ldot waits"></i> now, waits</span>
    <span><i class="sm-ldot run"></i> now, running</span><span><i class="sm-lring"></i> to go</span><span>faint: not on its way</span>
    <span class="sm-tip">${tip || "hover a box or tap a row: when, and why it moved"}</span></div>`;

  // map: the answer of /api/map; part: the picture's; tone: "waits", "run" or "merged" for the now box; view: {when}; onBox(id): a box was clicked
  const Diagram = ({map, part = "pr", tone, view, onBox}) => {
    const [svg, setSvg] = useState(""), [tip, setTip] = useState(""), [phone, setPhone] = useState(false);
    const frame = useRef(null);
    useEffect(() => { picture(part).then(setSvg); }, [part]);
    useEffect(() => {
      const el = frame.current && frame.current.querySelector("svg");
      if (!el) return;
      if (map.subtasks) mapLit.place(el, map.subtasks); else mapLit.light(el, map, tone);
    }, [svg, map, tone]);
    const box = e => e.target.closest && e.target.closest("g.b[data-state]");
    return html`<div class=${"sm-diagram" + (phone ? " open" : "")}>
      <button type="button" class="linkbtn sm-dfold" aria-expanded=${phone} onClick=${() => setPhone(!phone)}>${phone ? "⌄" : "›"} The diagram</button>
      <div class="sm-dframe smap" ref=${frame} dangerouslySetInnerHTML=${{__html: svg}}
        onMouseOver=${e => { const g = box(e); setTip(g && !map.subtasks ? mapLit.say(map, g, view) : ""); }} onMouseLeave=${() => setTip("")}
        onClick=${e => { const g = box(e); if (g) onBox(g.dataset.state); }}></div>
      <${Legend} tip=${tip}/>
    </div>`;
  };
  return {Diagram};
})();
