// ---------- the header's one row: the status's tail, then Buy me a coffee's and Update's words ----------
// The maintainer (2026-10-07), half the header row empty: "why is buy me a coffee button small? doesn't it have enough
// space?". A part goes only when the header would not fit on one row with it, measured: first the status's tail
// ("· again right after", "next in 40 s": its .tail parts), then Buy me a coffee's words, then Update's. The maintainer
// (2026-10-09), the buttons on a second row while a check ran: "header breaks again when checks are done": a check's
// longer status drops its own tail before any button moves. A resize measures afresh; a change inside the row gives
// the tail back with a character to spare (Check now and the interval, after the status, move with it), a button's
// words only with SPARE px to spare and never while a check runs, and words a check took (its chip's words longer for
// a while) wait for the next resize, so the chip's countdown and Check now move no button. With all of them gone and
// the row still too narrow, the header is two rows: the whole status, the buttons' icons alone; back to one row only
// with ROWS_SPARE px to spare, never while a check runs: the room a check's shorter words leave stays after the
// status, so the row is as wide as when last measured two rows.
const headerFit = (() => {
  const SHORT = "short";                               // the header's class that hides the status's tail
  const ROOM = "--status-room";                        // the header's property: the room kept after the status (headerfit.css)
  const STEPS = ["cup", "updicon"];                    // the header's classes, each takes one button's words
  const SPARE = 32;                                    // px: about four of the chip's characters
  const TAIL_SPARE = 8;                                // px: about one of them
  const ROWS_SPARE = 16;                               // px: about two, more than the age's words change by

  const parts = header => header.querySelectorAll(":scope > *, .hright > *");
  const oneRow = header => {                           // the middles of the parts shown are level (they are centred)
    const mids = [...parts(header)].map(e => e.getBoundingClientRect()).filter(b => b.width).map(b => b.top + b.height / 2);
    return Math.max(...mids) - Math.min(...mids) <= 2;
  };
  // a look: [the status's tail hidden, how many buttons show their icon alone]
  const shown = header => [header.classList.contains(SHORT), STEPS.filter(name => header.classList.contains(name)).length];
  const show = (header, [short, steps]) => {
    header.classList.toggle(SHORT, short);
    STEPS.forEach((name, i) => header.classList.toggle(name, i < steps));
  };
  const fits = (header, look, spare) => {
    show(header, look);
    header.style.paddingRight = spare ? spare + "px" : "";
    const fit = oneRow(header);
    header.style.paddingRight = "";
    return fit;
  };
  // the looks from the most words to the fewest, the status's tail first; floor: the buttons' words a check took
  const looks = floor => [[false, floor], ...Array.from({length: STEPS.length - floor + 1}, (_, i) => [true, floor + i])];
  const TWO_ROWS = [false, STEPS.length];

  // busy(): a check runs, its words shorter or longer for a while
  function mount(header, {busy}) {
    // taken: how many buttons' words a check took; held: the status's width when last measured two rows
    let width = -1, frame = 0, taken = 0, twoRows = false, held = 0;
    const status = () => header.querySelector(".chip").getBoundingClientRect().width;
    const run = () => {
      cancelAnimationFrame(frame); frame = 0;
      const resized = header.clientWidth !== width, was = shown(header);
      width = header.clientWidth;
      header.style.removeProperty(ROOM);
      if (resized) taken = 0;
      else if (twoRows && busy()) {                    // a check's shorter words give no room back: two rows stay
        header.style.setProperty(ROOM, Math.max(0, held - status()) + "px");
        return;
      }
      const list = looks(taken), now = list.findIndex(([short, steps]) => short === was[0] && steps === was[1]);
      let at = resized ? 0 : twoRows ? list.length - 1 : Math.max(0, now), fit;
      // the status's tail comes back with TAIL_SPARE px to spare, a button's words with SPARE, never while a check runs
      while (at > 0 && (list[at - 1][1] === list[at][1] ? fits(header, list[at - 1], TAIL_SPARE)
        : !busy() && fits(header, list[at - 1], SPARE))) at--;
      const spare = twoRows && !resized ? ROWS_SPARE : 0;   // two rows become one only with room to spare
      while (!(fit = fits(header, list[at], spare)) && at < list.length - 1) at++;
      const look = fit ? list[at] : TWO_ROWS;
      if (!resized && busy() && look[1] > was[1]) taken = look[1];
      twoRows = !fit;
      show(header, look);
      if (twoRows) held = status();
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
