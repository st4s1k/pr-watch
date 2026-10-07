// ---------- the header's words: Buy me a coffee's and Update's, while its one row has room for them ----------
// The maintainer (2026-10-07), half the header row empty: "why is buy me a coffee button small? doesn't it have enough
// space?". A button shows its icon alone only when the header would not fit on one row with its words, measured:
// Buy me a coffee's go first, then Update's. A resize measures afresh; a change inside the row gives words back only
// with SPARE px to spare and never while a check runs, and words a check took (its chip's words longer for a while)
// wait for the next resize, so the chip's countdown and Check now move nothing.
const headerFit = (() => {
  const STEPS = ["cup", "updicon"];                    // the header's classes, each takes one button's words
  const SPARE = 32;                                    // px: about four of the chip's characters

  const parts = header => header.querySelectorAll(":scope > *, .hright > *");
  const oneRow = header => {                           // the middles of the parts shown are level (they are centred)
    const mids = [...parts(header)].map(e => e.getBoundingClientRect()).filter(b => b.width).map(b => b.top + b.height / 2);
    return Math.max(...mids) - Math.min(...mids) <= 2;
  };
  const show = (header, steps) => STEPS.forEach((name, i) => header.classList.toggle(name, i < steps));
  const fits = (header, steps, spare) => {
    show(header, steps);
    header.style.paddingRight = spare ? spare + "px" : "";
    const fit = oneRow(header);
    header.style.paddingRight = "";
    return fit;
  };

  // busy(): a check runs, its words shorter or longer for a while
  function mount(header, {busy}) {
    let width = -1, frame = 0, taken = false;
    const run = () => {
      cancelAnimationFrame(frame); frame = 0;
      const resized = header.clientWidth !== width, was = STEPS.filter(name => header.classList.contains(name)).length;
      width = header.clientWidth;
      if (resized) taken = false;
      let steps = resized ? 0 : was;
      if (!resized && !taken && !busy()) while (steps > 0 && fits(header, steps - 1, SPARE)) steps--;
      while (steps < STEPS.length && !fits(header, steps, 0)) steps++;
      if (!resized && steps > was && busy()) taken = true;
      show(header, steps);
    };
    // a change inside the header is fitted before the frame paints; the header's own class and style are run's
    new MutationObserver(records => { if (records.some(r => r.target !== header)) run(); })
      .observe(header, {subtree: true, childList: true, characterData: true, attributes: true});
    const watch = new ResizeObserver(() => { if (!frame) frame = requestAnimationFrame(run); });   // fonts; no loop
    [header, ...parts(header)].forEach(e => watch.observe(e));
    addEventListener("resize", run);                   // before the frame paints, so a resize never shows two rows
  }

  return {mount};
})();
