window.__offv = (v) => {
  const ICO = {
    check: '<path d="M2.5 8a5.5 5.5 0 1 1 1.6 3.9M2.5 12.5V8.2H6.8"/>',
    review: '<path d="M2 3h12v8H6l-3 3v-3H2z"/>',
    update: '<path d="M8 2v8M4.5 6.5 8 10l3.5-3.5M3 13h10"/>'};
  const ic = k => `<span class="offi" title="${{check: "No PR checks", review: "No reviews", update: "No updates"}[k]}"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">${ICO[k]}</svg></span>`;
  const draw = () => {
    const t = $("chipText"), n = $("chipNext");
    if (v === "A") { t.innerHTML = 'Shut down <span class="offs">since 00:54</span>'; n.innerHTML = '<span class="offwhat">no checks · no reviews · no updates</span>'; }
    if (v === "B") { t.innerHTML = 'Shut down <span class="offs">since 00:54</span>'; n.innerHTML = `<span class="officons">${ic("check")}${ic("review")}${ic("update")}</span>`; }
    if (v === "C") { t.innerHTML = '<span class="off2"><span><b>Shut down</b> <span class="offs">since 00:54</span></span><span class="offwhat">Checks, reviews and updates are stopped</span></span>'; n.textContent = ""; }
  };
  const plain = renderChip; renderChip = function (...a) { plain.apply(this, a); draw(); }; draw();
  const s = document.createElement("style");
  s.textContent = `#chip .offs { color: var(--muted); font-weight: 500; } #chip .offwhat { color: var(--muted); font-weight: 500; font-size: 12.5px; }
  #chip .officons { display: inline-flex; gap: 6px; margin-left: 4px; }
  #chip .offi { position: relative; width: 22px; height: 22px; border-radius: 6px; background: var(--red-bg); color: var(--red); display: inline-flex; align-items: center; justify-content: center; }
  #chip .offi svg { width: 13px; height: 13px; } #chip .offi::after { content: ""; position: absolute; left: 3px; right: 3px; top: 50%; height: 1.5px; background: currentColor; transform: rotate(-35deg); }
  #chip .off2 { display: inline-flex; flex-direction: column; line-height: 1.25; } #chip .off2 .offwhat { font-size: 12px; }
  #chip { white-space: normal; } #chip .text { white-space: nowrap; } @media (max-width: 700px) { #chip:has(.offwhat):not(:has(.off2)) { flex-wrap: wrap; row-gap: 2px; border-radius: 14px; } #chip:has(.offwhat):not(:has(.off2)) .next { flex-basis: 100%; padding-left: 22px; } } #chip:has(.off2) { border-radius: 14px; padding-top: 6px; padding-bottom: 6px; }`;
  document.head.append(s);
};
