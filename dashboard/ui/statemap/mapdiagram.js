// ---------- "Where it is": the diagram beside the list (ui/statemap/, specs/state-map.md "The picture") ----------
// Diagram draws the ticket's one picture (GET /api/map/diagram, read once: its class rules scoped under .smap svg, and the picture without a style) and lights this PR's way through it
// (ui/statemap/maplit.js). Hover a box: the legend line says its when, by and why; a click picks its row in the list.
// "› The story's session" shows the picture's top part too. A PR with no ticket gets the PR's frame alone. Under 560 px the
// picture sits in "› The diagram", a fold whose frame scrolls sideways, never the page.
const mapDiagram = (() => {
  const {html, useState, useEffect, useRef} = htmPreact;
  let asked = null;
  const picture = () => asked || (asked = api.get("/api/map/diagram").then(a => a.ok ? `<style>@layer components { ${a.css} }</style>${a.svg}` : "").catch(() => { asked = null; return ""; }));

  const Legend = ({tip}) => html`<div class="sm-legend"><span><b class="sm-lok">✓</b> done</span><span><i class="sm-ldot waits"></i> now, waits</span>
    <span><i class="sm-ldot run"></i> now, running</span><span><i class="sm-lring"></i> to go</span><span>faint: not on its way</span>
    <span class="sm-tip">${tip || "hover a box or tap a row: when, and why it moved"}</span></div>`;

  // map: the answer of /api/map; tone: "waits" or "run" for the now box; view: {when}; onBox(id): a box was clicked
  function Diagram({map, tone, view, onBox}) {
    const [svg, setSvg] = useState(""), [tip, setTip] = useState(""), [session, setSession] = useState(false), [phone, setPhone] = useState(false);
    const frame = useRef(null);
    useEffect(() => { picture().then(setSvg); }, []);
    useEffect(() => {
      const el = frame.current && frame.current.querySelector("svg");
      if (!el) return;
      mapLit.light(el, map, tone);
      mapLit.crop(el, !map.ticket ? "pr" : session ? "all" : "step");
    }, [svg, map, tone, session]);
    const box = e => e.target.closest && e.target.closest("g.b[data-state]");
    return html`<div class=${"sm-diagram" + (phone ? " open" : "")}>
      <button type="button" class="linkbtn sm-dfold" aria-expanded=${phone} onClick=${() => setPhone(!phone)}>${phone ? "⌄" : "›"} The diagram</button>
      ${map.ticket && html`<button type="button" class="linkbtn sm-sfold" aria-expanded=${session} onClick=${() => setSession(!session)}>${session ? "⌄" : "›"} The story's session</button>`}
      <div class="sm-dframe smap" ref=${frame} dangerouslySetInnerHTML=${{__html: svg}}
        onMouseOver=${e => { const g = box(e); setTip(g ? mapLit.say(map, g, view) : ""); }} onMouseLeave=${() => setTip("")}
        onClick=${e => { const g = box(e); if (g) onBox(g.dataset.state); }}></div>
      <${Legend} tip=${tip}/>
    </div>`;
  }
  return {Diagram};
})();
