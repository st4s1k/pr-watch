(() => {   // Pause gone; the picker and Check now (words) joined in one shape at the right; Power alone at the left
  const s = document.createElement("style");
  s.textContent = `body.panel #pauseBtn { display: none !important; }
  body.panel .seg { margin-left: auto; display: inline-flex; align-items: stretch; height: 24px; border-radius: 7px;
    overflow: hidden; box-shadow: 0 0 0 1px var(--line); flex: none; }
  body.panel .seg > * { border-radius: 0 !important; margin: 0 !important; border: 0 !important; height: 24px !important; }
  body.panel .seg > * + * { box-shadow: -1px 0 0 rgba(0,0,0,.35); }
  body.panel .seg .every, body.panel .seg #everyBtn { display: inline-flex; align-items: center; }
  body.panel .seg #everyBtn { height: 24px; padding: 0 9px; border-radius: 0; background: var(--grey-bg); color: var(--text); font-size: 11.5px; }
  body.panel .seg #runBtn { padding: 0 11px; display: inline-flex; align-items: center; }
  body.panel .seg [hidden] { display: none !important; } body.panel.poff .seg { display: none !important; }`;
  document.head.append(s);
  const seg = document.createElement("span"); seg.className = "seg";
  $("panelTool").append(seg); seg.append($("everyPick"), $("runBtn"));
  const manualText = () => {
    const w = state.watcher;
    $("everyPick").style.display = w.off ? "none" : "";
    if (Number(w.interval) === 0 && !w.off && !w.checking)
      $("chipText").innerHTML = '<b>Manual</b> <span class="ssince">· press Check now · last check 20:45</span>';
  };
  const plain = panelChip;
  panelChip = function (...args) { plain.apply(this, args); manualText(); };
  window.__after = manualText;
})();
(() => { const s = document.createElement("style");                 // the picker's menu opens under the shape, at the right
  s.textContent = `body.panel #everyMenu { left: auto; right: 10px; top: calc(100% - 2px); }`; document.head.append(s); })();
