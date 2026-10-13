(() => {   // the panel's picker menu, same pieces as the dashboard's (statuspill-menu-accepted), compact for 300 px
  const s = document.createElement("style");
  s.textContent = `body.panel #everyMenu { width: 280px; box-sizing: border-box; left: auto; right: 10px; top: calc(100% - 2px); padding: 10px 12px 12px; border-radius: 10px; }
  .pm .hw { display: flex; align-items: center; gap: 8px; font-size: 11.5px; font-weight: 650; color: var(--muted); white-space: nowrap; }
  .pm .hw .t { margin-left: auto; display: flex; align-items: center; gap: 5px; color: var(--text); font-weight: 500; }
  .pm .tp { padding: 2px 6px; border-radius: 6px; background: var(--bg); box-shadow: inset 0 0 0 1px var(--line); font-variant-numeric: tabular-nums; font-size: 12px; }
  .pm .tp b { font-weight: 600; padding: 0 1px; } .pm .tp b:first-child { background: var(--hl-bg); color: var(--hl); border-radius: 3px; }
  .pm .sw { width: 26px; height: 15px; border-radius: 8px; background: var(--green); position: relative; flex: none; }
  .pm .sw i { position: absolute; right: 2px; top: 2px; width: 11px; height: 11px; border-radius: 50%; background: #fff; }
  .pm .msep { height: 1px; background: var(--line); margin: 9px -12px 7px; }
  .pm .hd { font-size: 11px; font-weight: 650; color: var(--muted); margin: 4px 0 3px; }
  .pm .ch { display: flex; align-items: center; gap: 0; font-size: 11.5px; }
  .pm .ch span { padding: 2px 4px; border-radius: 5px; font-weight: 550; }
  .pm .ch span.sel { background: var(--hl-bg); color: var(--hl); font-weight: 650; }
  .pm .dur { margin-left: 4px; flex: none; display: inline-flex; align-items: baseline; gap: 1px; padding: 2px 5px; border-radius: 6px; background: var(--bg);
    box-shadow: inset 0 0 0 1px var(--line); font-size: 11.5px; font-variant-numeric: tabular-nums; }
  .pm .dur b { font-weight: 600; } .pm .dur b.e { color: var(--muted); font-weight: 450; } .pm .dur u { text-decoration: none; color: var(--muted); font-size: 10.5px; margin: 0 2px 0 1px; }`;
  document.head.append(s);
  const tp = h => `<span class="tp"><b>${h}</b>:<b>00</b></span>`;
  const ch = sel => `<div class="ch">${["manual","1m","5m","15m","30m","1h"].map(o => `<span class="${o === sel ? "sel" : ""}">${o}</span>`).join("")}<span class="dur"><b class="e">–</b><u>h</u><b class="e">––</b><u>m</u></span></div>`;
  window.__menu2 = () => {
    $("everyMenu").innerHTML = `<div class="pm"><div class="hw">Working hours<span class="sw"><i></i></span><span class="t">${tp("08")}–${tp("19")}</span></div>
      <div class="msep"></div><div class="hd">During hours</div>${ch("1m")}<div class="hd">After hours</div>${ch("1h")}</div>`;
  };
  const plain = window.__after; window.__after = () => { plain && plain(); };
})();
