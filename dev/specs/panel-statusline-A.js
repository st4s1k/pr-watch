(() => {
  const s = document.createElement("style");
  s.textContent = `body.panel .ptool { flex-wrap: wrap; row-gap: 5px; }
  body.panel .ptool .chip { order: 10; flex: 1 0 100%; }
  body.panel .ptool > .every { margin-right: auto; }
  body.panel .chip .text { white-space: normal; overflow: visible; }
  body.panel .chip .next { white-space: normal; overflow: visible; flex: 0 1 auto; }`;
  document.head.append(s);
  $("panelTool").insertBefore($("everyPick"), $("runBtn"));
})();
(() => {                                                // the coming Pause icon button, right of Check now (item "Power and Pause")
  const s = document.createElement("style");
  s.textContent = `body.panel #mockPause { flex: none; width: 26px; height: 22px; padding: 0; border-radius: 6px;
    display: inline-flex; align-items: center; justify-content: center; }
  body.panel #mockPause svg { width: 11px; height: 11px; } body.panel #mockPause.on { color: var(--amber); }`;
  document.head.append(s);
  const p = document.createElement("button"); p.id = "mockPause";
  $("panelTool").append(p);
  window.__pause = () => {
    const w = state.watcher, paused = state.health && state.health.kind === "paused";
    p.style.display = w.off ? "none" : ""; p.classList.toggle("on", paused);
    p.innerHTML = paused ? '<svg viewBox="0 0 16 16" fill="currentColor"><path d="M4 2.5v11l9-5.5z"/></svg>'
      : '<svg viewBox="0 0 16 16" fill="currentColor"><rect x="3.5" y="2.5" width="3" height="11" rx="1"/><rect x="9.5" y="2.5" width="3" height="11" rx="1"/></svg>';
  };
})();
window.__after = () => window.__pause();
