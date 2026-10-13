window.__st = (kind) => {
  const iso = ms => new Date(ms).toISOString(), N = Date.now(), S = state, W = S.watcher;
  S.health = {level: "green", kind: "ok", text: "OK"}; Object.assign(W, {running: true, paused: null, off: null, checking: false, asked: false, afterHours: null, interval: 60, lastFinished: iso(N - 20000), lastEnd: iso(N - 20000)});
  if (kind === "after") Object.assign(W, {lastFinished: iso(N - 35 * 60000), lastEnd: iso(N - 35 * 60000), afterHours: {every: 3600, next: iso(N + 25 * 60000), from: "08:00"}});
  if (kind === "manual") Object.assign(W, {interval: 0, lastFinished: iso(N - 3 * 3600000), lastEnd: iso(N - 3 * 3600000)});
  if (kind === "off") { S.health = {level: "grey", kind: "off", text: "Off", since: iso(N - 2 * 3600000)}; W.off = {since: iso(N - 2 * 3600000)}; W.running = false; }
  const hm = d => new Date(d).toTimeString().slice(0, 5);
  const fix = () => {
    const w = state.watcher, chip = $("chip"), eb = $("everyBtn"), run = $("runBtn"), ep = $("everyPick");
    if (kind === "after") { const m = eb && eb.querySelector(".moon"); if (m) m.remove();          // 1 · tint kept, no moon, plain "every 1h"
      if (eb) { [...eb.childNodes].forEach(n => { if (n.nodeType === 3) n.textContent = n.textContent.replace(/after hours · /, ""); });
        if (!eb.querySelector(".pchev")) eb.insertAdjacentHTML("beforeend", '<svg class="pchev" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3 4.5 6 7.5 9 4.5"/></svg>'); }
      $("chipText").textContent = "OK · 35 min ago"; $("chipNext").textContent = "next " + hm(w.afterHours.next); }
    // 2 · Manual: the status keeps the shipped "Manual · …" (status and picker are on different rows now)
    if (kind === "off") { ep.hidden = false; ep.style.display = ""; run.style.display = ""; run.disabled = true; eb.disabled = true;       // 3 · greyed, disabled
      run.classList.add("offgrey"); eb.classList.add("offgrey");
      chip.classList.remove("manual"); const hand = chip.querySelector(".hand"); if (hand) hand.style.display = "none";   // no hand when shut down
      const ring = $("ring"); if (ring) ring.style.display = "none";
      if (!chip.querySelector(".offdot")) chip.insertAdjacentHTML("afterbegin", '<span class="offdot"></span>');
      const strip = $("offStrip"); if (strip) strip.style.display = "none"; }                                  // no strip: the status and the green Power say it
  };
  const plain = renderChip; renderChip = function (...a) { plain.apply(this, a); fix(); };
  const pp = window.renderPresets; if (typeof pp === "function") window.renderPresets = renderPresets = function (...a) { pp.apply(this, a); fix(); };
  const s = document.createElement("style");
  s.textContent = `#chip .offdot { width: 9px; height: 9px; border-radius: 50%; background: var(--red); flex: none; margin: 0 4px 0 6px; }
  #controls .offgrey { background: var(--grey-bg) !important; color: var(--muted) !important; border-color: transparent !important; filter: none !important; cursor: not-allowed; opacity: .75; }`;
  document.head.append(s);
  renderHeader();
};
window.__menu = (hoursOn, custom) => {      // 4-6 · the picker's menu: hours row with time fields; During / After hours; words + duration
  const tp = h => `<span class="tf"><b>${h}</b>:<b>00</b></span>`;
  const ch = (sel, dur) => `<div class="mch">${["manual","1m","5m","15m","30m","1h"].map(o => `<span class="${o === sel ? "sel" : ""}">${o}</span>`).join("")}`
    + (dur ? `<span class="dur on"><b class="hi">2</b><u>h</u><b>00</b><u>m</u></span>` : `<span class="dur"><b class="e">–</b><u>h</u><b class="e">––</b><u>m</u></span>`) + `</div>`;
  const sw = on => `<span class="msw${on ? " on" : ""}"><i></i></span>`;
  const html = `<div class="mm"><div class="mhd">Working hours${sw(hoursOn)}${hoursOn ? `<span class="mt">${tp("08")}<span class="d">–</span>${tp("19")}</span>` : ""}</div>`
    + (hoursOn ? "" : `<div class="moff">off: the same at any hour</div>`) + `<div class="mline"></div>`
    + (hoursOn ? `<div class="mh">During hours</div>${ch("1m")}<div class="mh">After hours</div>${ch(custom ? "" : "1h", custom)}` : `<div class="mh">Check every</div>${ch("1m")}`) + `</div>`;
  openEveryMenu(true); const m = $("everyMenu"); m.innerHTML = html; m.dataset.drawn = "mock";
  const s = document.createElement("style");
  s.textContent = `#everyMenu { width: auto !important; min-width: 360px; padding: 14px 16px !important; left: 0 !important; right: auto !important; }
  .mm { font: 13px -apple-system, sans-serif; color: var(--text); }
  .mhd { display: flex; align-items: center; gap: 10px; font-size: 12px; font-weight: 650; color: var(--muted); white-space: nowrap; }
  .mhd .mt { margin-left: auto; display: flex; align-items: center; gap: 8px; color: var(--text); font-weight: 400; font-size: 13px; } .mhd .d { color: var(--muted); }
  .tf { padding: 3px 9px; border-radius: 7px; background: var(--bg); box-shadow: inset 0 0 0 1px var(--line); font-variant-numeric: tabular-nums; }
  .tf b { font-weight: 600; padding: 0 2px; } .tf b:first-child { background: var(--hl-bg); color: var(--hl); border-radius: 4px; }
  .msw { width: 30px; height: 18px; border-radius: 9px; background: var(--grey-bg); box-shadow: inset 0 0 0 1px var(--line); position: relative; flex: none; }
  .msw i { position: absolute; top: 2px; left: 2px; width: 14px; height: 14px; border-radius: 50%; background: #fff; } .msw.on { background: var(--green); box-shadow: none; } .msw.on i { left: 14px; }
  .moff { color: var(--muted); font-size: 12px; margin-top: 6px; } .mline { height: 1px; background: var(--line); margin: 12px -16px 8px; }
  .mh { color: var(--muted); font-size: 12px; font-weight: 650; margin: 6px 0 4px; }
  .mch { display: flex; align-items: center; gap: 2px; margin-left: -8px; } .mch span { padding: 4px 8px; border-radius: 6px; font-weight: 550; }
  .mch span.sel { background: var(--hl-bg); color: var(--hl); font-weight: 650; }
  .mch .dur { margin-left: 6px; display: inline-flex; align-items: baseline; gap: 2px; padding: 3px 8px; border-radius: 7px; background: var(--bg); box-shadow: inset 0 0 0 1px var(--line); font-variant-numeric: tabular-nums; }
  .mch .dur b { font-weight: 600; padding: 0 2px; } .mch .dur b.e { color: var(--muted); font-weight: 450; } .mch .dur u { text-decoration: none; color: var(--muted); font-size: 11.5px; margin-right: 3px; }
  .mch .dur.on { box-shadow: inset 0 0 0 1px var(--hl); } .mch .dur.on b.hi { background: var(--hl-bg); color: var(--hl); }`;
  document.head.append(s);
};
