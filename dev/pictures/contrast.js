// shoot.py --scan: walks every visible element that has its own text, finds what it sits on (the first opaque
// background below it; a gradient counts with each of its colour stops, also a "fill" border-image; see-through
// layers are blended over it) and returns the ones under 4.5:1 (3:1 for large text: 24px, or 18.66px bold).
(() => {
  const COLOR = /(rgba?\(|color\(srgb\s)([^)]+)\)/;   // what it reads; a color-mix() comes as color(srgb ...)
  const parse = c => {                     // [r, g, b, a], r g b 0 to 255; null for a colour it cannot read
    const m = String(c).match(COLOR); if (!m) return null;
    const p = m[2].split(/[ ,\/]+/).filter(Boolean).map(Number);
    const scale = m[1].startsWith("color") ? 255 : 1;   // color(srgb ...): its channels 0 to 1
    const out = [p[0] * scale, p[1] * scale, p[2] * scale, p.length > 3 ? p[3] : 1];
    return out.every(Number.isFinite) ? out : null;
  };
  const blend = (top, under) => { const a = top[3];
    return [0, 1, 2].map(i => top[i] * a + under[i] * (1 - a)).concat([1]); };
  const lum = c => { const ch = v => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
    return 0.2126 * ch(c[0]) + 0.7152 * ch(c[1]) + 0.0722 * ch(c[2]); };
  const ratio = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
  const hex = c => "#" + c.slice(0, 3).map(v => Math.round(v).toString(16).padStart(2, "0")).join("") + (c[3] < 1 ? `@${c[3].toFixed(2)}` : "");
  const stopsOf = image => {               // colour stops of every gradient but tiny dots (stars)
    if (!image || image === "none") return [];
    const out = []; let depth = 0, start = 0; const parts = [];
    for (let i = 0; i < image.length; i++) {
      if (image[i] === "(") depth++; else if (image[i] === ")") depth--;
      else if (image[i] === "," && depth === 0) { parts.push(image.slice(start, i)); start = i + 1; }
    }
    parts.push(image.slice(start));
    for (const part of parts) {
      if (!/gradient\(/.test(part)) continue;
      const size = part.match(/radial-gradient\(\s*([\d.]+)px\s+([\d.]+)px/);
      if (size && Number(size[1]) < 10) continue;
      for (const m of part.matchAll(new RegExp(COLOR, "g"))) { const c = parse(m[0]); if (c) out.push(c); }
    }
    return out;
  };
  const path = el => { const bits = [];
    for (let e = el; e && e !== document.body && bits.length < 6; e = e.parentElement) {
      let s = e.tagName.toLowerCase();
      if (e.id) { s += "#" + e.id; bits.unshift(s); break; }
      if (e.classList.length) s += "." + [...e.classList].slice(0, 2).join(".");
      bits.unshift(s);
    }
    return bits.join(" > "); };
  const backgrounds = el => {              // the possible colours right under el's text, or null
    const layers = [];
    let base = null;
    for (let e = el; e; e = e.parentElement) {
      const s = getComputedStyle(e);
      const color = parse(s.backgroundColor);
      const stops = stopsOf(s.backgroundImage).concat(/fill/.test(s.borderImageSlice) ? stopsOf(s.borderImageSource) : []);
      const opaqueStops = stops.filter(c => c[3] >= 1);
      if (opaqueStops.length && opaqueStops.length === stops.length) { base = opaqueStops; layers.push({stops: []}); break; }
      if (!color) return null;             // a background it cannot read: the text is skipped
      if (stops.length) layers.push({stops: stops.filter(c => c[3] > 0)});
      if (opaqueStops.length) { base = opaqueStops.concat(color[3] >= 1 ? [color] : []); break; }
      if (color[3] >= 1) { base = [color]; break; }
      if (color[3] > 0) layers.push({color});
    }
    if (!base) base = [[255, 255, 255, 1]];
    let out = base;
    for (let i = layers.length - 1; i >= 0; i--) {
      const l = layers[i];
      if (l.color) out = out.map(c => blend(l.color, c));
      if (l.stops && l.stops.length) out = out.concat(...l.stops.map(s => out.map(c => blend(s, c))));
    }
    return out;
  };
  const hits = [];
  const els = [...document.querySelectorAll("body *")];
  for (const el of els) {
    if (["SCRIPT", "STYLE", "svg", "path", "circle", "OPTION"].includes(el.tagName)) continue;
    const field = el.matches("input[type=text], input[type=number], input[type=search], input[type=password], textarea") && el.value;
    const text = field ? el.value : [...el.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent).join("").trim();
    if (!text) continue;
    if (!el.getClientRects().length) continue;
    const s = getComputedStyle(el);
    if (s.visibility === "hidden") continue;
    let opacity = 1;
    for (let e = el; e; e = e.parentElement) opacity *= Number(getComputedStyle(e).opacity);
    if (opacity < 0.05) continue;
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;
    const fg = parse(s.color);
    if (!fg) continue;                     // a colour it cannot read (oklch(), lab(), ...): skipped
    const size = Number.parseFloat(s.fontSize), weight = Number(s.fontWeight) || 400;
    const need = size >= 24 || (size >= 18.66 && weight >= 700) ? 3 : 4.5;
    const disabled = !!el.closest("button:disabled, [aria-disabled=true], .switch.dim, .switch.busy, .presets.busy, body.stale");
    const under = backgrounds(el);
    if (!under) continue;
    let worst = null;
    for (const bg of under) {
      const text = blend([fg[0], fg[1], fg[2], fg[3] * opacity], bg);
      const value = ratio(text, bg);
      if (!worst || value < worst.value) worst = {value, bg};
    }
    if (worst && worst.value < need)
      hits.push({path: path(el), text: text.slice(0, 50), color: hex(fg) + (opacity < 1 ? ` x${opacity.toFixed(2)}` : ""),
                 background: hex(worst.bg), ratio: Math.round(worst.value * 100) / 100, need, size, weight, disabled});
  }
  return hits;
})()
