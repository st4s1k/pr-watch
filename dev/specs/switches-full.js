load = async () => {}; window.load = load;
(() => {   // Notifications: a bell button in the header; Automatic review: on the Repos heading, in line with the repos' Auto review switches
  const nsw = document.getElementById("notifySw"), asw = document.getElementById("autoSw"), on = document.getElementById("notify").checked;
  const BELL = '<svg viewBox="0 0 16 16" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7a4 4 0 0 1 8 0v3l1.2 2H2.8L4 10z"/><path d="M6.5 13.5a1.6 1.6 0 0 0 3 0"/></svg>';
  const bell = document.createElement("button"); bell.className = "gear bell" + (on ? " on" : ""); bell.title = on ? "Notifications on: click to turn them off (a critical error always notifies)" : "Notifications off: click to turn them on";
  bell.innerHTML = BELL; document.querySelector(".hright").insertBefore(bell, document.getElementById("gearBtn"));
  nsw.remove(); (nsw.previousElementSibling && nsw.previousElementSibling.classList.contains("sep")) && nsw.previousElementSibling.remove();
  const h2 = [...document.querySelectorAll("section > h2")].find(h => h.textContent.trim() === "Repos");
  const auto = asw.closest(".auto") || asw; const cnt = document.getElementById("autoCount");
  h2.classList.add("rh"); const lab = asw.querySelector("span:last-child"); if (lab && lab.firstChild) lab.firstChild.textContent = "Automatic review";
  h2.append(auto);
  document.querySelectorAll("#controls .sep").forEach(x => { const n = x.nextElementSibling; if (!n || n.id === "powerBtn" || n.classList.contains("sep")) x.remove(); });
  const s = document.createElement("style");
  s.textContent = `.gear.bell { display: inline-flex; align-items: center; justify-content: center; } .gear.bell.on { color: var(--text); }
  section > h2.rh { display: flex; align-items: center; justify-content: space-between; padding-right: 14px; }
  section > h2.rh .auto, section > h2.rh .switch { text-transform: none; letter-spacing: 0; font-size: 13.5px; color: var(--text); font-weight: 550; gap: 10px; }
  section > h2.rh .autocount { display: inline; margin-left: 8px; font-size: 12px; }`;
  document.head.append(s);
})();
(() => {   // the heading's switch in the same column as the repos' switches, its label the same words
  const h2 = document.querySelector("section > h2.rh"), lab = document.querySelector("#autoSw > span:last-child");
  if (lab && lab.firstChild) lab.firstChild.textContent = "Auto review";
  document.getElementById("autoSw").title = "Automatic review, for all repos: off, no review starts by itself (each repo's switch below as well)";
  const cnt = document.getElementById("autoCount"); if (cnt) cnt.style.display = "none";
  const rs = document.querySelector("#repoList .switch"); if (rs) { document.getElementById("autoSw").className = rs.className; }
  const rl = document.querySelector("#repoList .switch > span:last-child"), hl = document.querySelector("#autoSw > span:last-child");
  if (rl && hl) { const c = getComputedStyle(rl); hl.style.fontSize = c.fontSize; hl.style.fontWeight = c.fontWeight; }
  const repoTrack = document.querySelector("#repoList .switch .track"), headTrack = document.querySelector("#autoSw .track");
  if (repoTrack && headTrack) { const dx = headTrack.getBoundingClientRect().left - repoTrack.getBoundingClientRect().left;
    const pr = parseFloat(getComputedStyle(h2).paddingRight) || 0; h2.style.paddingRight = (pr + dx) + "px"; }
  const s = document.createElement("style");
  s.textContent = `#controls { min-height: 0; }`;
  document.head.append(s);
})();
(() => {   // Power at the far right of the controls row; the bell exactly as round and as big as ⚙; the heading switch as small as the repos'
  const pw = document.getElementById("powerBtn"); pw.style.marginLeft = "auto";
  const gear = document.getElementById("gearBtn"), bell = document.querySelector(".gear.bell"), g = gear.getBoundingClientRect();
  Object.assign(bell.style, {width: g.width + "px", height: g.height + "px", minWidth: g.width + "px", padding: "0", borderRadius: "50%", flex: "none"});
  const rt = document.querySelector("#repoList .switch .track"), ht = document.querySelector("#autoSw .track");
  if (rt && ht) { const r = rt.getBoundingClientRect(); Object.assign(ht.style, {width: r.width + "px", height: r.height + "px"}); }
})();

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

(() => {   // the picker: text centred, a drawn chevron pinned at its right edge (no ▾ character), a fixed width
  const CHEV = '<svg class="pchev" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3 4.5 6 7.5 9 4.5"/></svg>';
  const fix = () => { const b = document.getElementById("everyBtn"); if (!b) return;
    const car = b.querySelector(".caret"); if (car) car.remove();
    if (!b.querySelector(".pchev")) b.insertAdjacentHTML("beforeend", CHEV); };
  const plain = window.renderPresets; if (typeof plain === "function") window.renderPresets = renderPresets = function (...a) { plain.apply(this, a); fix(); };
  fix();
  const s = document.createElement("style");
  s.textContent = `#controls #everyBtn { position: relative; width: 120px; padding: 0 28px 0 14px !important; text-align: center; }
  #controls #everyBtn .pchev { position: absolute; right: 11px; top: 50%; width: 12px; height: 12px; transform: translateY(-50%); color: var(--muted); }`;
  document.head.append(s);
})();

(() => {   // tabs into the main column only; the links into the top of the side column
  const tabrow = document.querySelector(".tabrow"), links = tabrow.querySelector(".links");
  const main = document.querySelector(".prsbox"), side = document.querySelector(".side");
  main.insertBefore(tabrow, main.firstElementChild);
  const lb = document.createElement("div"); lb.className = "sidelinks"; lb.append(links); side.insertBefore(lb, side.firstElementChild);
  const s = document.createElement("style");
  s.textContent = `.prsbox > .tabrow { margin: 0 0 14px; } .prsbox > .tabrow .tabs { flex-wrap: wrap; }
  .sidelinks { display: flex; justify-content: flex-start; gap: 18px; height: 52px; align-items: center; margin: 0 0 14px; padding: 0 4px; }
  .sidelinks .links { display: flex; gap: 18px; margin: 0; }`;
  document.head.append(s);
})();
(() => { const s = document.createElement("style");   // the tab container fills the main column; a thin line between tabs
  s.textContent = `.prsbox > .tabrow { display: block; } .prsbox > .tabrow .tabs { display: flex; width: 100%; box-sizing: border-box; }
  .prsbox > .tabrow .tabs .tab { flex: none; }

  .prsbox > .tabrow .tabs .tab.on { border-radius: 10px; box-shadow: none; }
`;
  document.head.append(s); })();

(() => {   // the side column's links as they will be with the queued Logs sheet: Logs · Check for updates · Errors, one line
  document.querySelectorAll(".sidelinks .links a, .sidelinks .links button").forEach(a => { const t = a.textContent.trim();
    if (t === "Events log") a.textContent = "Logs"; else if (t === "Actions log" || t === "Activity") a.style.display = "none"; });
  const s = document.createElement("style"); s.textContent = `.sidelinks .links a, .sidelinks .links button { white-space: nowrap; }`; document.head.append(s);
})();

(() => {   // phone: Title > buttons > status > control bar
  const s = document.createElement("style");
  s.textContent = `@media (max-width: 700px) {
    header { display: flex !important; flex-direction: column !important; align-items: stretch !important; gap: 10px !important; }
    header .titlebox { order: 1; } header .hright { order: 2; justify-content: flex-end !important; margin: 0 !important; flex-wrap: nowrap !important; align-self: stretch; }
    header #chip { order: 3; align-self: stretch; justify-content: flex-start; }
    #controls { flex-wrap: nowrap !important; margin-top: 10px !important; } header { margin-bottom: 0 !important; padding-bottom: 0 !important; }
  }`;
  document.head.append(s);
})();
(() => {   // phone: the version in the top right corner, on the title's row; the icon buttons under it, aligned right
  if (innerWidth > 700) return;
  const v = document.getElementById("versionBtn"), header = document.querySelector("header"), tb = header.querySelector(".titlebox");
  const top = document.createElement("div"); top.className = "ptop"; header.insertBefore(top, tb); top.append(tb, v);
  const s = document.createElement("style");
  s.textContent = `@media (max-width: 700px) { header .ptop { order: 1; display: flex; align-items: flex-start; justify-content: space-between; gap: 10px; }
    header .ptop { flex-direction: row !important; } header .ptop .titlebox { min-width: 0; order: 0 !important; text-align: left !important; flex: 1 1 auto; } header .ptop #versionBtn { flex: none; margin-top: 4px; order: 1 !important; } }`;
  document.head.append(s);
})();
