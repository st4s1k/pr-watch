window.__rowsB = () => {   // Events rows in Activity/Recent's style: an icon chip, one bold line, the time under it
  const ICON = {new: ["+", "var(--me)"], push: ["⟜", "var(--me)"], reply: ["💬", "var(--me)"]};
  const row = (k, text, when, extra) => `<div class="arow"><span class="aic ${k}">${{new: "+", push: "", reply: ""}[k]}</span>`
    + `<div><div class="atx">${text}</div><div class="awh">${when}${extra ? " · " + extra : ""}</div></div></div>`;
  const list = document.querySelector(".lday").parentNode;
  [...list.querySelectorAll(".lrow")].forEach(r => r.remove());
  const days = list.querySelectorAll(".lday");
  days[0].insertAdjacentHTML("afterend", row("new", "web #81: new PR by lena · Move the footer", "18:18 · 9 h ago", "120 lines · review: notify only (off)")
    + row("push", "web #80: pushed 0700000 → 0800000", "19:18 · 8 h ago", "52 lines · review: auto")
    + row("reply", "api #209: new replies from james", "23:30 · 4 h ago", "291 lines · review: auto"));
  days[1].insertAdjacentHTML("afterend", row("new", "api #215: new PR by lena · Fix a typo in the README", "00:18 · 3 h ago", "2 lines · review: auto"));
  const s = document.createElement("style");
  s.textContent = `.arow { display: flex; gap: 12px; padding: 10px 2px; border-bottom: 1px solid var(--line); align-items: flex-start; }
  .aic { width: 28px; height: 28px; border-radius: 8px; flex: none; display: grid; place-items: center; background: var(--me-bg); color: var(--me); font-weight: 700; }
  .aic.push::before { content: ""; width: 10px; height: 10px; border: 2px solid currentColor; border-radius: 50%; }
  .aic.reply::before { content: ""; width: 12px; height: 9px; border: 2px solid currentColor; border-radius: 2px; }
  .atx { font-weight: 650; color: var(--text); } .awh { color: var(--muted); font-size: 13px; margin-top: 2px; }`;
  document.head.append(s);
};
