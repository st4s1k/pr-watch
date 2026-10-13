(() => {   // the status (ring, state, next in) back in the header; the interval picker stays in the control bar after Check now
  const chip = document.getElementById("chip"), every = document.getElementById("everyPick"), run = document.getElementById("runBtn");
  const tb = document.querySelector("header .titlebox"); tb.after(chip);
  run.after(every);
  const pw = document.getElementById("powerBtn");
  const a = document.createElement("span"); a.className = "cbsep"; every.before(a);
  const b = document.createElement("span"); b.className = "cbsep"; pw.before(b);
  const s = document.createElement("style");
  s.textContent = `#controls .cbsep { display: inline-block; width: 1px; height: 24px; background: var(--line); flex: none; }
  #controls #powerBtn { margin-left: 0 !important; } #controls #everyPick { margin-right: auto; }
  #controls #everyBtn { height: 34px; padding: 0 14px; border-radius: 9px; font-size: 13px; }`;
  document.head.append(s);
})();
(() => {   // phone: Title > buttons > status > control bar
  const s = document.createElement("style");
  s.textContent = `@media (max-width: 700px) {
    header { display: flex !important; flex-direction: column !important; align-items: stretch !important; gap: 10px !important; }
    header .titlebox { order: 1; } header .hright { order: 2; justify-content: flex-start !important; margin: 0 !important; flex-wrap: nowrap !important; }
    header #chip { order: 3; align-self: stretch; justify-content: flex-start; }
    #controls { flex-wrap: nowrap !important; margin-top: 10px !important; } header { margin-bottom: 0 !important; padding-bottom: 0 !important; }
  }`;
  document.head.append(s);
})();
