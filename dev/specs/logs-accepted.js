window.__logs2 = (active) => {
  openActivity();
  const p = $("activityPanel");
  const s = document.createElement("style");
  s.textContent = `#actTitle:focus, #errTitle:focus { outline: none !important; box-shadow: none !important; }
  .ltabs { display: flex; gap: 2px; margin: 12px 0 12px; border-bottom: 1px solid var(--line); }
  .ltabs button { border: 0; background: none; padding: 7px 12px 9px; font: inherit; font-weight: 600; color: var(--muted);
    border-bottom: 2px solid transparent; margin-bottom: -1px; }
  .ltabs button.on { color: var(--text); border-bottom-color: var(--primary-ink); }
  .ltabs .n { margin-left: 6px; font-size: 11px; color: var(--muted); }
  .lbar { display: flex; align-items: center; gap: 12px; padding: 0 0 12px; border-bottom: 1px solid var(--line); }
  .lbar input[type=search] { flex: 1; font: inherit; padding: 6px 10px; border-radius: 8px; border: 1px solid var(--line); background: var(--bg); color: var(--text); }
  .lbar label { display: inline-flex; align-items: center; gap: 6px; color: var(--muted); font-weight: 550; }
  .lbar select { font: inherit; padding: 4px 8px; border-radius: 8px; border: 1px solid var(--line); background: var(--bg); color: var(--text); }
  .lday { margin: 14px 0 4px; font-size: 12px; font-weight: 650; letter-spacing: .06em; color: var(--muted); text-transform: uppercase; }
  .lrow { display: flex; align-items: baseline; gap: 10px; padding: 8px 2px; border-bottom: 1px solid var(--line); }
  .lrow .t { color: var(--muted); font-variant-numeric: tabular-nums; width: 44px; flex: none; }
  .lrow .tag { flex: none; } .lrow a { color: var(--blue); font-weight: 600; text-decoration: none; } .lrow .w { color: var(--muted); }
  .lfoot { display: flex; justify-content: space-between; padding: 12px 2px 0; color: var(--muted); font-size: 12.5px; } .lfoot a { color: var(--blue); }`;
  document.head.append(s);
  $("actTitle").textContent = "Logs";
  const t = document.createElement("div"); t.className = "ltabs";
  t.innerHTML = [["Events", 4], ["Activity", null]].map(([n, c]) => `<button class="${n === active ? "on" : ""}">${n}${c != null ? `<span class="n">${c}</span>` : ""}</button>`).join("");
  const head = $("actTitle").closest("div").parentNode; head.parentNode.insertBefore(t, head.nextSibling);
  if (active === "Events") {
    [...t.parentNode.children].filter(e => e !== t && e !== head).forEach(e => e.style.display = "none");
    const v = document.createElement("div");
    const row = (time, repo, n, text, why) => `<div class="lrow"><span class="t">${time}</span><span class="tag">${repo}</span><a>#${n}</a><span>${text}</span><span class="w">· ${why}</span></div>`;
    v.innerHTML = `<div class="lbar"><label>Repo <select><option>All</option></select></label><input type="search" placeholder="Filter: a PR number, a person, a word">
      <label><input type="checkbox" checked> Follow new lines</label></div>
      <div class="lday">Yesterday</div>
      ${row("18:18", "web", 81, "new PR by lena: Move the footer · 120 lines", "review: notify only (off)")}
      ${row("19:18", "web", 80, "pushed 0700000 → 0800000 · 52 lines", "review: auto")}
      ${row("23:30", "api", 209, "new replies or reviews from james · 291 lines", "review: auto")}
      <div class="lday">Today</div>
      ${row("00:18", "api", 215, "new PR by lena: Fix a typo in the README · 2 lines", "review: auto")}
      <div class="lfoot"><span>events.log · 4 lines · newest at the bottom</span><a>Show the file in Finder</a></div>`;
    t.parentNode.appendChild(v);
  }
};
