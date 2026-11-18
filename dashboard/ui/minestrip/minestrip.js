// ---------- My PRs: where a PR of yours stands, Review → Fix → Push → Merge ----------
// The maintainer, 2026-10-10: "now looks better" (~/.pr-watch-dev/mockups/specs/mycard-owners-accepted.png; mockups/mycard-rival, extra.css:
// .rv-strip, .rv-stage). Under an opened card's title, equal columns on the card's own surface, as My PRs' flow
// (ui/mineflow/): a dot each, a line between two, the stage's name and one fact centred under its dot. Done: green and a
// solid line. Now: red when stuck, blue only while something runs on it (a session, the review, Auto-push), amber while
// it waits (on you, a teammate's approval, checks: tone() says which). Ahead: a hollow ring, a dashed line. A phone shows
// each fact as one word. Option built: a Built step first, done (the ticket's Read, Plan, Build, Test and PR: a PR is
// open). prw works the steps out, each the first row that holds in its table (crates/features/cards/src/minesteps.rs: the
// review, the open items and their owners, your calls, the staged fixes, the checks, the approval, the branch and Merge's
// line) and draws an opened card's bar (crates/features/pages/templates/mine_steps.html); this part draws the same bar from
// pr.mineSteps for the tour's sample and the ticket card's steps (ui/groupcard/): keep both alike. A step whose session
// works is "active" (its dot breathes, a muted line says what the session does), one that waits on a person (Merge) is
// "waiting", a still hollow dot (the maintainer, 2026-10-21: "I don't see anything moving, is it doing anything?").
// The page's esc; a view gives {when, seconds, span}.
const mineStrip = (() => {
  const SAID = {done: "done", stuck: "stuck", run: "running", you: "yours", waits: "waits", wait: "ahead"};   // a state in one word: a screen reader's, a phone's fact
  const tone = running => running ? "run" : "waits";    // the one colour rule: blue while something runs on it, amber while it waits

  const slot = (kind, key, tag = "span") => `<${tag} data-push${kind}="${key}"></${tag}>`;   // ui/autofix/ drawPush() fills it: the fixed button, the phone's word, the panel
  const factHtml = st => st.link ? esc(st.lead) + sessionLink.text(st.link)   // "… · with " and the session's link
    : st.url ? `<a href="${esc(st.url)}" target="_blank" rel="noopener">${esc(st.fact)}</a>`
    : st.clock ? esc(st.lead) + ownerUi.clock(st.since, esc(st.clock)) : esc(st.fact);   // its clock ticks (ui/owner/)
  function stage(st, view, key = "") {                  // st: a step of pr.mineSteps; the ticket card's has a name, state and fact only
    const now = st.doing || "", time = st.doingSince ? view.span(view.seconds(st.doingSince)) : "";
    const said = `${st.name}: ${[SAID[st.state], st.fact].filter(Boolean).join(", ")}${st.push ? ` · fixed ${st.push}` : ""}${now ? `, ${now}${time && ` · ${time}`}` : ""}`;
    return `<div class="${["mstage", st.state, st.life].filter(Boolean).join(" ")}" role="listitem" aria-label="${esc(said)}"><span class="mdot" aria-hidden="true"></span><i class="mdrift" aria-hidden="true"></i><b>${
      st.name}</b><span class="mfact"${st.hint ? ` title="${esc(st.hint)}"` : ""}>${factHtml(st)}${st.push ? ` <span class="nb">· ${slot("fix", key)}</span>` : ""}</span>${now ? `<span class="mdoing" title="${esc(now)}">${esc(now)}${time && ` · ${ownerUi.clock(st.doingSince, esc(time))}`}</span>` : ""}<span class="mword"${
      st.push ? `>${slot("word", key)}` : ` aria-hidden="true">${SAID[st.state]}`}</span></div>`;   // a push's word is its button: it stays out of aria-hidden
  }
  const BUILT = {name: "Built", state: "done", fact: ""};   // the ticket's Read, Plan, Build, Test, PR in one step: done once a PR is open
  const html = (pr, view = ownerUi.view(), {built} = {}) => ((all, key) => `<div class="mstrip${built ? " built" : ""}" role="list" aria-label="Where it stands">${
    all.map(st => stage(st, view, key)).join("")}</div>${all.some(st => st.push) ? slot("panel", key, "div") : ""}`)(   // the push's fix list hangs under the strip
    [...(built ? [BUILT] : []), ...(pr.mineSteps || [])], esc(`${pr.repo}#${pr.number}`));   // built: Built first

  const view = {when: iso => iso ? "17:23" : "", seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => "3 min", local: true};   // the UI kit's
  const step = (name, state, fact) => ({name, state, fact, lead: fact, clock: "", since: "", link: null, url: "", hint: "", push: 0, person: false, life: "",
    doing: "", doingClock: "", doingSince: ""});
  const waits = [step("Push", "wait", "after the fixes"), step("Merge", "wait", "after the push")];
  const pr = mineSteps => ({pr: {repo: "api", number: 195, mineSteps}, view});
  return Object.assign(part("minestrip", {kind: "bar", note: "Where a PR stands: Review, Fix, Push, Merge.", draw: (el, {pr, view}) => { el.innerHTML = html(pr, view); }, frame: "panel minestrip-frame", states: {
    "a fix stuck": pr([step("Review", "done", "17:23 \u00b7 4 found"), step("Fix", "stuck", "0 of 4 \u00b7 stuck"), ...waits]),
    "a review running": pr([step("Review", "run", "since 17:19"), step("Fix", "wait", "after the review"), ...waits]),
    "fixes staged, Auto-push on": pr([step("Review", "done", "17:23 \u00b7 2 found"), step("Fix", "done", "2 settled"),
      step("Push", "run", "Auto-push"), step("Merge", "wait", "after the push")]),
  }}), {stage, html, tone});
})();
