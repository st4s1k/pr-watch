// ---------- Repos: the side column's list of the watched repos, each with its own Auto review switch, and their count ----------
// Before each name, main's own CI as a dot (ui/cidot/): what it means on hover, a click opens its check or checks.
// With Automatic review off for all repos (the switch on the Repos heading) each repo's switch is greyed and disabled,
// keeping its own position; on again, they are as they were. Settings → Repos & rules greys its switches the same way.
const repoList = (() => {
  const {html, render} = htmPreact;
  const allOffHover = where => `Automatic review is off for all repos: turn it on ${where} to use this repo's switch`;

  function Repos({list, onSwitch}) {                   // list: slice()'s rows; onSwitch(name, on, switchElement)
    if (!list.length) return html`<div class="repo-line meta">No repos</div>`;
    return list.map(r => html`<div class="repo-line" key=${r.name}>
      <${ciDot.Dot} said=${r.ci}/>
      <a class="name" href=${r.url} target="_blank" rel="noopener">${r.name}</a>
      ${r.error && html`<span class="err" title=${r.error}>!</span>`}
      <span class="count">${`${r.open} open${r.asOf && " · as of " + r.asOf}`}</span>
      <span class="spacer"></span>
      <label class=${"switch small wordsfirst" + (r.allOn ? "" : " dim")} title=${r.allOn ? undefined : allOffHover("above")}>
        <input type="checkbox" data-auto-repo=${r.name} aria-label=${"Auto review for " + r.name} checked=${r.autoReview} disabled=${!r.allOn}
          onChange=${e => onSwitch(r.name, e.target.checked, e.target.closest(".switch"))}/><span
          class="track"></span><span><${switchHelp.Circle} id="repo_auto_review"/></span></label>
    </div>`);
  }

  // The rows from the status's repos: one repo's (only: its name) or all, the ones with an error first, each with its
  // main's CI dot (ui/cidot/); when(iso) says a time as the page does; allOn: Automatic review for all repos.
  // Auto-rebase has no switch here: the one by My PRs' title is for every repo
  const slice = (all, only, when, allOn = true) => [...all].filter(r => !only || r.name === only)
    .sort((a, b) => (b.error ? 1 : 0) - (a.error ? 1 : 0))
    .map(r => ({name: r.name, url: r.url || "", error: r.error || "", open: (r.prs || []).length,
      asOf: r.stale && r.asOf ? when(r.asOf) : "", autoReview: r.autoReview !== false, allOn, ci: ciDot.of(r.mainCi, when, r)}));

  const draw = (el, {list, onSwitch = () => {}, hover}) => {
    render(html`<${Repos} list=${list} onSwitch=${onSwitch}/>`, el);
    if (hover) showHover(el, ".name");
  };

  function mount(el, onSwitch, count) {                // the store's "repos" slice into el, and its length into count, from now on
    store.subscribe("repos", list => { draw(el, {list, onSwitch}); count.textContent = list.length || ""; });
  }

  const row = (name, more = {}) => Object.assign({name, url: "https://github.com/acme/" + name, error: "", open: 2, asOf: "", autoReview: true,
    allOn: true, ci: ciDot.sample.green}, more);
  return Object.assign(part("repos", {kind: "row", note: "The side column's list of repos.",
    lacks: {busy: "None. Not checked."},
    draw, frame: "panel repos", states: {
    normal: {list: [row("api"), row("web", {open: 0, autoReview: false})]},
    hover: {list: [row("api"), row("web", {open: 0, autoReview: false})], hover: true},
    disabled: {list: [row("api", {allOn: false}), row("web", {autoReview: false, allOn: false})]},   // Auto review off for all repos: each switch is greyed
    error: {list: [row("api", {error: "HTTP 502 from GitHub", asOf: "14:41"}), row("web")]},
    "long name": {list: [row("a-repository-with-a-very-long-name-that-wraps", {open: 12})]},
    "none": {list: []},
    "main's CI": {list: [row("orders"), row("trading", {ci: ciDot.sample.red}), row("billing", {ci: ciDot.sample.running}),
      row("platform", {ci: ciDot.sample.none}), row("payments", {ci: ciDot.sample.unknown})]},
  }}), {slice, mount, allOffHover});
})();
