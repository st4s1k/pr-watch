// ---------- one repo's row in the Read GitHub step, and what it opens to (look: mockups/checksteps-full) ----------
// The row: › the repo, a bar where its read ran (split into its calls when it made more than one or retried one; amber is
// slow), its seconds; a click opens it: its calls, each with a thin bar exactly under its part of the row's, only when
// there is more than one or a retry, then the repo's PRs with what changed since the check before. A shut row still shows
// its changed PRs and, for a repo that failed, why. readrows.js draws all the rows on one scale.
const readRepo = (() => {
  const {html} = htmPreact;
  const QUIET = ["no change", "first look"];             // what a PR says when nothing moved
  const secs = (from, to) => Math.max(0, (Date.parse(to) - Date.parse(from)) / 1000);
  const words = s => `${Math.round(s * 10) / 10} s`;
  const retries = n => n === 2 ? "retried once" : n === 3 ? "retried twice" : `retried ${n - 1} times`;
  const changed = pr => pr.said.some(s => !QUIET.includes(s.text));
  const said = pr => `#${pr.number} · ${pr.said.map(s => s.text).join(" · ")}`;
  const split = repo => repo.calls.length > 1 || repo.calls.some(c => c.tries > 1);   // its calls are shown apart

  const Bar = ({from, to, slow, thin, place}) => html`<i class=${"cs-bar" + (slow ? " slow" : "") + (thin ? " thin" : "")} style=${place(from, to)}></i>`;
  const Track = ({children}) => html`<span class="cs-track"><s class="cs-slot"></s>${children}</span>`;

  const Call = ({call, place}) => html`<div class="cs-gw cs-call"><span class="cs-tn cs-cn"><span>${call.name}</span>${call.tries > 1 ? html`<span class="cs-cd warn">${retries(call.tries)}</span>` : null}</span>
    <${Track}><${Bar} from=${call.start} to=${call.end} slow=${call.slow} thin=${true} place=${place}/><//>
    <span class=${"cs-ts" + (call.slow ? " warn" : "")}>${words(secs(call.start, call.end))}</span></div>`;

  const Open = ({repo, prs, place}) => html`<div class="cs-blk">${split(repo) ? repo.calls.map(call => html`<${Call} key=${call.name} call=${call} place=${place}/>`) : null}
    ${prs.length ? prs.map((pr, i) => html`<div class=${"cs-pr" + (!i && split(repo) ? " first" : "") + (changed(pr) ? " warn" : "")}>${said(pr)}</div>`)
      : html`<div class=${"cs-pr" + (split(repo) ? " first" : "")}>no PRs</div>`}</div>`;

  const Repo = ({repo, prs, open, onOpen, place}) => {
    const parts = !repo.start ? [] : split(repo) ? repo.calls : [{start: repo.start, end: repo.end, slow: repo.slow}];
    return html`<div class=${"cs-rw" + (open ? " open" : "")} data-repo=${repo.name}>
      <button class="cs-gw" aria-expanded=${open} onClick=${() => onOpen(repo.name)}><span class="cs-tn"><span class=${caretUi.cls(open)} aria-hidden="true"></span>${repo.name}</span>
        <${Track}>${parts.map((part, i) => html`<${Bar} key=${i} from=${part.start} to=${part.end} slow=${part.slow} place=${place}/>`)}<//>
        <span class=${"cs-ts" + (repo.slow ? " warn" : "")}>${repo.start ? words(secs(repo.start, repo.end)) : ""}</span></button>
      ${repo.error ? html`<div class="cs-tc warn">failed: ${repo.error}</div>` : null}
      ${open ? html`<${Open} repo=${repo} prs=${prs} place=${place}/>`
        : prs.filter(changed).map(pr => html`<div class="cs-tc warn">${said(pr)}</div>`)}</div>`;
  };

  return {Repo, secs};
})();
