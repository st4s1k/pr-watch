// ---------- "Where it is": the diagram beside the list (ui/statemap/, specs/state-map.md "The picture") ----------
// Diagram draws one part of the picture, the PR's by default (GET /api/map/diagram?part=pr, read once: its class rules scoped
// under .smap svg, and the picture without a style), lights this PR's way through it (ui/statemap/maplit.js), or a ticket's
// steps ("step") with a story's subtasks on the boxes they are in, or a reviewed PR's ("review"). It fills its
// pane, centred; it zooms and pans (ui/statemap/mapzoom.js). Hover a box (half a second): a tooltip under it says its when, by and why; a click picks its row in the
// list. Under 560 px the picture sits in "› The diagram", a fold whose frame scrolls sideways, never the page.
const mapDiagram = (() => {
  const {html, useState, useEffect, useLayoutEffect, useRef} = htmPreact;
  const asked = {};                                     // each part's picture, read once
  const picture = part => asked[part] || (asked[part] = api.get(part === "review" ? "/api/map/review/diagram" : "/api/map/diagram", {part}).then(a => a.ok ? `<style>@layer components { ${a.css} }</style>${a.svg}` : "").catch(() => { delete asked[part]; return ""; }));

  const Legend = () => html`<div class="sm-legend"><span><b class="sm-lok">✓</b> done</span><span><i class="sm-ldot waits"></i> now, waits</span>
    <span><i class="sm-ldot run"></i> now, running</span><span><i class="sm-lring"></i> to go</span><span>faint: not on its way</span></div>`;

  // a box's words in a tooltip (ui/tipplace/), never in the layout: 500 ms after the pointer rests on a box, at once when
  // another box follows within 300 ms of the last; hidden 100 ms after the pointer leaves, at once by Esc or a click
  const {WAIT, LEAVE, WARM, GAP} = tipTimes;
  const useBoxTip = () => {
    const [tip, setTip] = useState(null), tipEl = useRef(null);
    const at = useRef({box: null, wait: 0, gone: 0, shown: false, last: 0});
    const hide = () => {
      const a = at.current;
      clearTimeout(a.wait); clearTimeout(a.gone);
      if (a.shown) a.last = Date.now();
      a.shown = false; a.box = null; setTip(null);
    };
    useLayoutEffect(() => { if (tip) tipPlace(tipEl.current, tip.box, GAP, GAP); }, [tip]);
    useEffect(() => {
      const esc = e => { if (e.key === "Escape") hide(); };
      document.addEventListener("keydown", esc);
      return () => { document.removeEventListener("keydown", esc); clearTimeout(at.current.wait); clearTimeout(at.current.gone); };
    }, []);
    const over = (g, words) => {                        // the pointer is on box g (or on none: null)
      const a = at.current;
      if (g === a.box) return;
      clearTimeout(a.wait); clearTimeout(a.gone);
      a.box = g;
      if (!g) { a.gone = setTimeout(hide, LEAVE); return; }
      const show = () => { a.shown = true; setTip({box: g, words}); };
      if (a.shown || Date.now() - a.last < WARM) show(); else a.wait = setTimeout(show, WAIT);
    };
    return {tip, tipEl, over, hide};
  };

  // map: the answer of /api/map; part: the picture's; tone: "waits", "run" or "merged" for the now box; view: {when}; onBox(id): a box was clicked
  const Diagram = ({map, part = "pr", tone, view, onBox}) => {
    const [svg, setSvg] = useState(""), [phone, setPhone] = useState(false), hover = useBoxTip();
    const frame = useRef(null), zoom = mapZoom.useZoom(frame, hover.hide);
    useEffect(() => { picture(part).then(setSvg); }, [part]);
    useEffect(() => {
      const el = frame.current && frame.current.querySelector("svg");
      if (!el) return;
      if (map.subtasks) mapLit.place(el, map.subtasks); else mapLit.light(el, map, tone);
    }, [svg, map, tone]);
    useEffect(() => { zoom.fit(); }, [svg]);            // a new picture starts at Fit
    const box = e => e.target.closest && e.target.closest("g.b[data-state]");
    return html`<div class=${"sm-diagram" + (phone ? " open" : "")}>
      <button type="button" class="linkbtn sm-dfold" aria-expanded=${phone} onClick=${() => setPhone(!phone)}>${phone ? "⌄" : "›"} The diagram</button>
      <${mapZoom.Controls} zoom=${zoom}/>
      <div class="sm-dframe smap" ref=${frame} dangerouslySetInnerHTML=${{__html: svg}}
        onMouseOver=${e => { const g = box(e); hover.over(g && !map.subtasks ? g : null, g && !map.subtasks ? mapLit.say(map, g, view) : ""); }}
        onMouseLeave=${() => hover.over(null)}
        onClick=${e => { if (zoom.dragged()) return; hover.hide(); const g = box(e); if (g) onBox(g.dataset.state); }}></div>
      ${hover.tip && html`<div class="swtip sm-hover" ref=${hover.tipEl} aria-hidden="true">${hover.tip.words}</div>`}
      <${Legend}/>
    </div>`;
  };
  return {Diagram};
})();
