// ---------- the Read GitHub step's rows: one per repo on one time scale (look: mockups/checksteps-full) ----------
// The watcher saves each repo's read in the step (bin/checksteps/reads.py): when it ran, its gh calls (merged by name) and
// which are slow. The bars sit on one scale, seconds from the step's start, with a line behind all the rows
// (one overlay, the rows' own surfaces keep it from crossing text); a row is readrepo.js's. A step with no "repos" (a
// check saved before this) has only its lines. The maintainer, 2026-10-20: "yes" to the full-panel picture; "why not
// make each repo a potential spoiler instead of adding a new spoiler under it".
const readRows = (() => {
  const {html, useState, useRef, useLayoutEffect} = htmPreact;
  const STEPS = [1, 2, 5, 10, 15, 20, 30, 60, 120, 300, 600];   // s between the lines of the scale, the smallest that fits
  const LABEL = 28, GAP = 16;                                    // px: a label ("45 s") and the air between two

  // the step: the smallest whose labels sit a label plus a gap apart on an axis trackPx wide
  function stepFor(total, trackPx) {
    return STEPS.find(step => trackPx * step / Math.max(total, step) >= LABEL + GAP) || STEPS[STEPS.length - 1];
  }

  // the scale: seconds from the step's start to the last end, up to the next line
  function scale(step, trackPx) {
    const last = Math.max(0, ...step.repos.filter(r => r.end).map(r => readRepo.secs(step.startedAt, r.end)));
    const every = stepFor(last, trackPx), total = Math.max(every, Math.ceil(last / every) * every);
    const at = iso => `${(readRepo.secs(step.startedAt, iso) / total * 100).toFixed(3)}%`;
    return {total, every, place: (from, to) => ({left: at(from), width: `${(readRepo.secs(from, to) / total * 100).toFixed(3)}%`})};
  }

  // the axis's real width, again when the panel's width changes
  function useWidth(ref) {
    const [px, setPx] = useState(580);
    useLayoutEffect(() => {
      const measure = () => ref.current && ref.current.clientWidth && setPx(ref.current.clientWidth);
      measure();
      const watch = new ResizeObserver(measure);
      watch.observe(ref.current);
      return () => watch.disconnect();
    }, []);
    return px;
  }

  const Gantt = ({step, prs, opened, onOpen}) => {
    const track = useRef(null), {total, every, place} = scale(step, useWidth(track));
    const ticks = Array.from({length: total / every + 1}, (_, i) => i * every);
    return html`<div class="cs-gantt"><div class="cs-grid">${ticks.map(s => html`<u key=${s} style=${{left: `${s / total * 100}%`}}></u>`)}</div>
      <div class="cs-gw cs-axis"><span class="cs-tn"></span><span class="cs-track" ref=${track}>${ticks.map(s => html`<em key=${s} style=${s === total ? {right: 0} : {left: `${s / total * 100}%`}}>${s === total ? `${s} s` : s}</em>`)}</span><span class="cs-ts"></span></div>
      ${step.repos.map(repo => html`<${readRepo.Repo} key=${repo.name} repo=${repo} prs=${(prs || []).filter(pr => pr.repo === repo.name)}
        open=${opened.includes(repo.name)} onOpen=${onOpen} place=${place}/>`)}</div>`;
  };

  // step: the Read GitHub step; prs: the check's every PR's line; opened: the names of the repos open
  const Body = ({step, prs, opened, onOpen}) => step.repos
    ? html`<${Gantt} step=${step} prs=${prs} opened=${opened} onOpen=${onOpen}/>`
    : (step.lines || []).map(line => html`<div class=${"cs-line" + (line.amber ? " warn" : "")}>${line.text}</div>`);

  return {Body, stepFor};
})();
