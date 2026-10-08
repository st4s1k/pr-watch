// ---------- a review queue's workers: the − 1 + stepper on its head, the question before more (dashboard/workerask.py) ----------
const workerUi = (() => {
  const workers = n => `${n} worker${n === 1 ? "" : "s"}`;

  // a queue's head: its name, "Nothing queued" when empty, the stepper and "worker · N busy" (look A, mockups/
  // redesign-rows: .qrow, .step, .wl). − and + keep their ids and data-workers: the page binds them; at an end greyed
  function head({queue, name, n, busy, most, empty}) {
    const whose = queue === "mine" ? "private reviews of your PRs" : "reviews of other people's PRs";
    const step = (by, sym, end, why, what) => `<button class="wsb" id="wk-${queue}-${by > 0 ? "up" : "down"}" data-workers="${queue}"`
      + ` data-step="${by}" aria-label="${name}: ${what}"` + (end ? ` aria-disabled="true" title="${why}"`
      : ` title="${what[0].toUpperCase() + what.slice(1)}${by > 0 ? ": more usage at the same time, asks first" : ""}"`) + `>${sym}</button>`;
    return `<div class="lhead"><span class="wtitle">${name}</span><span class="wctl" title="${workers(n)}: ${busy} busy, `
      + `${Math.max(n - busy, 0)} free. Each worker is one Claude session on the ${whose}, side by side; each one uses usage at the same time">`
      + `<span class="wstep">${step(-1, "−", n <= 1, "1 at least", "one worker less")}<b>${n}</b>`
      + `${step(1, "+", n >= most, `${most} at most`, "one more worker")}</span>`
      + `<span class="wlab">worker${n === 1 ? "" : "s"}<small>${busy} busy</small></span></span></div>`
      + (empty ? '<div class="when lnone">Nothing queued</div>' : "");
  }

  const cost = ({reviews, mb, of}, least, esc) => `<div class="costline">` + (mb == null
    ? `Each review here used: not known yet.<small>Fewer than ${least} ${esc(reviews)} so far.</small>`
    : `Each review here used about <b>${mb} MB</b> on this Mac.<small>The average of the last ${of} ${esc(reviews)}.</small>`) + "</div>";
  async function raise(a, {ask, esc, when}) {          // the answer's "ask", with the page's ask(): true on its yes
    const note = a.always ? `Past ${a.past} this asks every time.`
      : `A yes keeps this quiet until ${when(a.quietUntil)}; a higher number asks again after that.`;
    return await ask({title: a.title, sub: esc(a.sub), body: (a.costs || []).map(c => cost(c, a.least, esc)).join(""),
      buttons: [{html: `<span class="left">${esc(note)}</span>`}, {label: "Cancel", value: "cancel"},
        {label: a.yes, value: "go", primary: true}], focus: "cancel"}) === "go";
  }
  return {head, workers, raise};
})();
