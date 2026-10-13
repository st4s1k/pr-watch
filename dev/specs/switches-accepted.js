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
