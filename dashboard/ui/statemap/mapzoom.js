// ---------- Stages' diagram zoom: pinch, ⌘ + scroll, wheel and drag, −, + and Fit (ui/statemap/, DECISIONS "Stages: the diagram fills its pane and zooms") ----------
// useZoom(frame, onMove) puts a transform on the frame's svg (z from 1 to 4; fx, fy: the shift, as fractions of the svg's box, kept inside
// [1 - z, 0] so the picture never leaves its pane). Pinch (ctrl + wheel in Chrome, gesture events in Safari) and ⌘ + scroll zoom around the
// pointer; zoomed in, scroll or drag moves the picture; at Fit the wheel is the popup's. onMove() runs at each move (the hover tip hides).
// Controls({zoom}) is −, the percent, + and Fit at the pane's top right. Each opening starts at Fit (statemap.js remounts the panel).
const mapZoom = (() => {
  const {html, useState, useEffect, useRef} = htmPreact;
  const MAX = 4, STEP = .25, DRAG = 3;                  // the largest zoom, a − or + press, the pixels past which a press is a drag
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  const pixels = (e, d) => e.deltaMode === 1 ? d * 16 : d;   // a wheel in lines (Firefox) as pixels
  const phone = () => matchMedia("(max-width: 560px)").matches;   // the fold under 560 px stays as it is: no zoom

  const useZoom = (frame, onMove) => {
    const [pct, setPct] = useState(100);
    const view = useRef({z: 1, fx: 0, fy: 0, moved: false}), tell = useRef(onMove);
    tell.current = onMove;
    const svg = () => frame.current && frame.current.querySelector("svg");

    const apply = () => {
      const el = svg(), v = view.current;
      if (!el) return;
      v.z = clamp(v.z, 1, MAX);
      v.fx = clamp(v.fx, 1 - v.z, 0); v.fy = clamp(v.fy, 1 - v.z, 0);
      el.style.transform = v.z === 1 ? "" : `translate(${v.fx * 100}%, ${v.fy * 100}%) scale(${v.z})`;
      frame.current.classList.toggle("zoomed", v.z > 1);
      setPct(Math.round(v.z * 100));
      tell.current();
    };
    const zoomAt = (u, w, z2) => {                      // (u, w): the spot to hold still, as fractions of the svg's box on screen
      const v = view.current, z = v.z, to = clamp(z2, 1, MAX);
      v.fx = u - (u - v.fx) * to / z; v.fy = w - (w - v.fy) * to / z; v.z = to;
      apply();
    };
    const pan = (dx, dy) => {                           // pixels
      const el = svg(), v = view.current;
      v.fx -= dx / el.clientWidth; v.fy -= dy / el.clientHeight;
      apply();
    };
    const spot = e => {                                 // the pointer's place in the svg's box on screen, as fractions
      const el = svg(), r = el.getBoundingClientRect(), v = view.current;
      return [(e.clientX - r.left) / el.clientWidth + v.fx, (e.clientY - r.top) / el.clientHeight + v.fy];
    };

    useEffect(() => {
      const box = frame.current, v = view.current;
      let from = null, start = 1;                       // the press that may become a drag; the zoom a Safari pinch began at
      const wheel = e => {
        if (!svg() || phone()) return;
        if (e.ctrlKey || e.metaKey) {                   // a pinch follows each event; a notch of a wheel is one ~10 % step
          const d = pixels(e, e.deltaY);
          zoomAt(...spot(e), v.z * Math.exp(-Math.sign(d) * Math.min(Math.abs(d), 10) / 100));
        } else if (v.z > 1) pan(pixels(e, e.deltaX || (e.shiftKey ? e.deltaY : 0)), e.shiftKey ? 0 : pixels(e, e.deltaY));
        else return;                                    // at Fit the wheel scrolls the popup
        e.preventDefault();
      };
      const gestureStart = e => { if (phone()) return; start = v.z; e.preventDefault(); };
      const gestureChange = e => { if (phone()) return; if (svg()) zoomAt(...spot(e), start * e.scale); e.preventDefault(); };
      const down = e => { v.moved = false; if (e.button === 0 && v.z > 1 && !phone()) from = {x: e.clientX, y: e.clientY}; };
      const move = e => {
        if (!from) return;
        if (!(e.buttons & 1)) { up(e); return; }        // the press ended where this box did not see it
        const dx = e.clientX - from.x, dy = e.clientY - from.y;
        if (!v.moved && Math.hypot(dx, dy) < DRAG) return;
        if (!v.moved) { v.moved = true; box.classList.add("dragging"); box.setPointerCapture(e.pointerId); }   // captured only now: a plain click still reaches its box
        pan(-dx, -dy);
        from = {x: e.clientX, y: e.clientY};
      };
      const up = e => {
        from = null; box.classList.remove("dragging");
        if (box.hasPointerCapture(e.pointerId)) box.releasePointerCapture(e.pointerId);
      };
      const on = [["wheel", wheel, {passive: false}], ["gesturestart", gestureStart], ["gesturechange", gestureChange],
        ["pointerdown", down], ["pointermove", move], ["pointerup", up], ["pointercancel", up]];
      on.forEach(([name, fn, opts]) => box.addEventListener(name, fn, opts));
      return () => on.forEach(([name, fn, opts]) => box.removeEventListener(name, fn, opts));
    }, []);

    return {
      pct,
      step: d => zoomAt(.5, .5, view.current.z + d),
      fit: () => { Object.assign(view.current, {z: 1, fx: 0, fy: 0}); apply(); },
      dragged: () => { const m = view.current.moved; view.current.moved = false; return m; },   // the click after a drag is not a pick
    };
  };

  const Controls = ({zoom}) => html`<div class="sm-zoom">
    <button type="button" class="small" aria-label="Zoom out" onClick=${() => zoom.step(-STEP)}>−</button>
    <span class="sm-pct">${zoom.pct}%</span>
    <button type="button" class="small" aria-label="Zoom in" onClick=${() => zoom.step(STEP)}>+</button>
    <button type="button" class="small" onClick=${() => zoom.fit()}>Fit</button></div>`;
  return {useZoom, Controls};
})();
