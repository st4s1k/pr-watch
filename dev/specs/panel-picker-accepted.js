(() => { const s = document.createElement("style");   // P2: each list on one short line
  s.textContent = `body.panel #everyMenu { width: 236px; padding: 6px 8px 8px; border-radius: 8px; }
  body.panel #everyMenu .msec { padding: 4px 2px 2px; font-size: 10.5px; }
  body.panel #everyMenu .ilist { display: flex; flex-wrap: nowrap; gap: 1px; padding: 0; }
  body.panel #everyMenu .ilist button { padding: 2px 6px; font-size: 11.5px; font-weight: 500; border-radius: 5px; }
  body.panel #everyMenu input { width: 40px !important; font-size: 11px !important; padding: 1px 0 !important; }
  body.panel #everyMenu .switch .track { transform: scale(.8); }`;
  document.head.append(s);
  window.__post2 = () => document.querySelectorAll("#everyMenu .ilist button").forEach(b => {
    b.textContent = b.textContent.replace(" min", "m").replace("1 hour", "1h").replace("manual", "manual"); });
  const plain = window.__after; window.__after = () => { plain && plain(); setTimeout(() => window.__post2(), 50); }; })();
