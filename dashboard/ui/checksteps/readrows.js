// ---------- the Read GitHub step's rows: one per repo on one time scale (look: mockups/checksteps-full) ----------
// The watcher saves each repo's read in the step (bin/checksteps/reads.py): when it ran, its gh calls (merged by name) and
// which are slow. The bars sit on one scale, seconds from the step's start, with a line every 3 s behind all the rows
// (one overlay, the rows' own surfaces keep it from crossing text); a row is readrepo.js's. A step with no "repos" (a
// check saved before this) has only its lines. The maintainer, 2026-10-20: "yes" to the full-panel picture; "why not
// make each repo a potential spoiler instead of adding a new spoiler under it".
const readRows = (() => {
  const {html} = htmPreact;
  const EVERY = 3;                                       // s between the lines of the scale

  // the scale: seconds from the step's start to the last end, up to the next line
  function scale(step) {
    const last = Math.max(0, ...step.repos.filter(r => r.end).map(r => readRepo.secs(step.startedAt, r.end)));
    const total = Math.max(EVERY, Math.ceil(last / EVERY) * EVERY);
    const at = iso => `${(readRepo.secs(step.startedAt, iso) / total * 100).toFixed(3)}%`;
    return {total, place: (from, to) => ({left: at(from), width: `${(readRepo.secs(from, to) / total * 100).toFixed(3)}%`})};
  }

  // step: the Read GitHub step; prs: the check's every PR's line; opened: the names of the repos open
  const Body = ({step, prs, opened, onOpen}) => {
    if (!step.repos) return (step.lines || []).map(line => html`<div class=${"cs-line" + (line.amber ? " warn" : "")}>${line.text}</div>`);
    const {total, place} = scale(step), ticks = Array.from({length: total / EVERY + 1}, (_, i) => i * EVERY);
    return html`<div class="cs-gantt"><div class="cs-grid">${ticks.map(s => html`<u key=${s} style=${{left: `${s / total * 100}%`}}></u>`)}</div>
      <div class="cs-gw cs-axis"><span class="cs-tn"></span><span class="cs-track">${ticks.map(s => html`<em key=${s} style=${s === total ? {right: 0} : {left: `${s / total * 100}%`}}>${s} s</em>`)}</span><span class="cs-ts"></span></div>
      ${step.repos.map(repo => html`<${readRepo.Repo} key=${repo.name} repo=${repo} prs=${(prs || []).filter(pr => pr.repo === repo.name)}
        open=${opened.includes(repo.name)} onOpen=${onOpen} place=${place}/>`)}</div>`;
  };

  return {Body};
})();
