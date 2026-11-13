// ---------- the gallery's states of "Where it is" (ui/statemap/statemap.js, maprows.js): fixtures only the gallery loads ----------
// A waiting PR, a fix session at work, three rounds, two PRs, a subtask, no ticket, a history kept from a day, one kept from a
// day with the card done before, nothing kept. dashboard/pages.py's LATER lists them apart, so the page itself never carries them.
(() => {
  const at = (hour, minute) => new Date(Date.UTC(2026, 9, 22, hour, minute)).toISOString();
  const row = (state, h, m, kind = "session", more = {}) => Object.assign({table: "pr", state, label: state, kind, first: at(h, m), last: at(h, m),
    count: 1, by: "check", why: ""}, more);
  const map = more => Object.assign({ok: true, pr: "api#195", ticket: "API-12", story: "API-12",
    prs: [{pr: "api#195", state: "Waits for GitHub", label: "Waits for GitHub"}], keptFrom: at(9, 0), partial: false,
    done: [row("In review", 9, 0, "session", {why: "1 finding from the 09:00 review"}), row("Fixing", 9, 5), row("Staged", 9, 20, "app"),
      row("Pushing", 9, 21, "app", {why: "pushed a03f047"})],
    taken: ["pr:>In review", "pr:In review>Fixing", "pr:Fixing>Staged", "pr:Staged>Pushing", "pr:Pushing>Waits for GitHub"],
    now: {part: "pr", state: "Waits for GitHub", label: "Waits for GitHub", since: at(9, 30), words: "checks run, then an approval", running: false},
    toGo: [{part: "pr", state: "Merging", label: "Merging", who: "you"}, {part: "pr", state: "Merged", label: "Merged", who: "GitHub"}]}, more);
  const state = (more, pr = null) => ({map: map(more), pr, view: {when: () => "09:30"}});
  const states = {
    "waits for GitHub": state({}),
    "a fix session runs": state({now: {part: "pr", state: "Fixing", label: "Fixing", since: at(9, 40), words: "2 findings", running: true}}),
    "In review, 3 rounds": state({done: [row("In review", 9, 0, "session", {count: 3, why: "1 finding"}), row("Fixing", 9, 5),
      row("Staged", 9, 20, "app"), row("Pushing", 9, 21, "app")]}),
    "two PRs": state({prs: [{pr: "api#195", state: "Waits for GitHub", label: "Waits for GitHub"},
      {pr: "web#7", state: "In review", label: "In review"}]}),
    "a subtask": state({ticket: "API-13", story: "API-12"}),
    "no ticket": state({ticket: null, story: null, done: [row("In review", 9, 0)]}),
    "history from Oct 22": state({partial: true, done: [row("Fixing", 9, 5)]}),
    "kept from 03:03, card done before": {map: map({done: [], partial: true, keptFrom: at(3, 3), taken: ["pr:>Waits for GitHub"],
      now: {part: "pr", state: "Waits for GitHub", label: "Waits for GitHub", since: at(3, 3), words: "an approval", running: false}}),
      pr: {repo: "api", number: 195, mineSteps: [{name: "Review", state: "done", fact: "01:24 \u00b7 1 found"}, {name: "Fix", state: "done", fact: "1 settled"},
        {name: "Push", state: "done", fact: "pushed aa8e194"}, {name: "Merge", state: "wait", fact: "an approval"}]}, view: {when: () => "01:24"}},
    "nothing kept": {map: null, pr: null, view: {when: () => ""}},
  };
  mapRows.states = states; parts.statemap.states = states;
})();
