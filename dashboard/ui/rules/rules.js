// ---------- Settings → Repos & rules, the rules: four groups, the most specific on top (Repo + author, Authors, Each
// repo, Everyone: RULE_PAGE.groups, from bin/settings/), the higher winning within one; inside a group, a zone per
// kind (a login's above a group's). Each rule reads as a sentence whose words are its dropdowns (ui/wordpick/); a new
// rule, on no repo and no author yet, waits under the list and moves to the top of its group once its words name one.
// Each rule answers one question, how its PRs are reviewed (RULE_PAGE.levels: four answers). config.json keeps the
// rules lowest first: lines() reads them back in that order. The built-in rules (the switches in Settings › Automation, What a review may do in Settings › Reviews)
// are ui/rulebuiltin's, the lowest line of their group. esc: common.js ----------
const RULE_PAGE = /*{{RULE_PAGE}}*/{};                 // bin/settings/ RULE_PAGE, as served
const rulesList = (() => {
  const ICON = {
    grip: '<svg class="ic" viewBox="0 0 16 16" fill="currentColor"><circle cx="6" cy="4" r="1.2"/><circle cx="10" cy="4" r="1.2"/><circle cx="6" cy="8" r="1.2"/><circle cx="10" cy="8" r="1.2"/><circle cx="6" cy="12" r="1.2"/><circle cx="10" cy="12" r="1.2"/></svg>',
    x: '<svg class="ic" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M4.5 4.5l7 7M11.5 4.5l-7 7"/></svg>',
    lock: '<svg class="ic" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="3.5" y="7" width="9" height="6.5" rx="1.5"/><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2"/></svg>',
    warn: '<svg class="ic wi" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M8 2.5l6 11H2z"/><path d="M8 7v3M8 11.8v.2"/></svg>',
  };
  const SWITCHES = Object.keys(RULE_PAGE.words || {});   // auto_approve, suggest_conflicts, investigate_checks
  const LEVEL = Object.fromEntries(RULE_PAGE.levels || []);
  const LEVELS = (RULE_PAGE.levels || []).map(([value, name]) => [value, name, (RULE_PAGE.said || {})[value]]);   // the
  // four answers as a word's choices: [value, its name in the menu, its word in the sentence where that differs]
  const verb = level => (RULE_PAGE.verbs || {})[level] || "get";   // "are" Not reviewed, "are reviewed" only when you ask

  // how specific a rule is, as settings' rule_rank: a repo 1, a group 2, a login 3, a repo and a group 4, a repo and a login 5
  function rank(repo, who, groups) {
    const author = !who ? 0 : Object.prototype.hasOwnProperty.call(groups, who) ? 2 : 3;
    return author + (repo ? (author ? 2 : 1) : 0);
  }

  // a setting the rule leaves to the rules below: "default (manual)" (the value they give), "default" when it differs
  function dflt(key, given) {
    if (!given || given.value === null || given.value === undefined) return "default";
    return `default (${key === "review_level" ? LEVEL[given.value] : RULE_PAGE.words[key][given.value ? 1 : 2]})`;
  }

  // one rule as a sentence; told: Save's problem with it; kept: ruleRepo.kept() of its repo before a redraw;
  // defaults: {key: {value, from}} (the check's, else the settings in Reviews)
  function row(rule, told, kept, defaults = {}) {
    const who = rule.group || rule.author || "", level = rule.review_level || "";
    const pick = (key, value) => wordPick.select({q: key, value, label: RULE_PAGE.words[key][3],
      choices: [["", dflt(key, defaults[key])], ["on", RULE_PAGE.words[key][1]], ["off", RULE_PAGE.words[key][2]]]});
    const tri = key => rule[key] === true ? "on" : rule[key] === false ? "off" : "";
    return `<div class="rr-row ruleline"${told ? ` data-told="${esc(told)}"` : ""}>`
      + `<button type="button" class="rr-grip" aria-label="Move this rule: drag it, or Alt+Up and Alt+Down" title="Drag within its group: the higher wins">${ICON.grip}</button>`
      + `<span class="rr-s"><span class="rr-in">In ${wordPick.select({q: "repo", value: "", choices: [], label: "Repo", empty: "any", none: "any repo",
        attrs: ` data-given="${esc(rule.repo || "")}" data-meant="${esc(kept && kept.value === (rule.repo || "") ? kept.repo : "")}"`})}, </span>`
      + `PRs by ${wordPick.text({q: "who", value: who, placeholder: "anyone", label: "Author: a login or a group; empty for anyone", list: "ruleAuthors"})} `
      + `<span class="rr-verb">${verb(level)}</span> `
      + wordPick.select({q: "review_level", value: level, label: "How these PRs are reviewed",
        choices: [["", dflt("review_level", defaults.review_level)], ...LEVELS]})
      + SWITCHES.map(key => ` <span class="rr-opt" data-opt="${key}">· ${esc(RULE_PAGE.words[key][0])} ${pick(key, tri(key))}</span>`).join("")
      + `<span class="rr-found"></span></span>`
      + `<button type="button" class="rr-x" data-drop aria-label="Remove this rule" title="Remove this rule">${ICON.x}</button></div>`;
  }

  // what a row shows for its answer: its verb, the approval only where a review can approve
  function shape(line) {
    const level = line.querySelector('[data-q="review_level"]').value;
    line.querySelector(".rr-verb").textContent = verb(level);
    line.querySelectorAll(".rr-opt").forEach(opt => {
      opt.hidden = level === "none" || opt.dataset.opt === "auto_approve" && level === "comments";
    });
  }

  // a rule as Save sends it ({} for a blank row, left out); groups: the groups as edited
  function ruleOf(line, groups) {
    const get = key => line.querySelector(`[data-q="${key}"]`).value.trim(), rule = {}, who = get("who"), level = get("review_level");
    if (get("repo")) rule.repo = get("repo");
    if (who) rule[Object.prototype.hasOwnProperty.call(groups, who) ? "group" : "author"] = who;
    if (level) rule.review_level = level;
    SWITCHES.forEach(key => {
      const on = get(key), applies = level !== "none" && !(key === "auto_approve" && level === "comments");
      if (on && applies) rule[key] = on === "on";       // Comments only never approves; Not reviewed sets nothing more
    });
    return rule;
  }

  function header() {
    return `<div class="rr-head"><div class="rr-title">Rules</div><div class="rr-help">${esc(RULE_PAGE.help || "")}</div></div>`;
  }
  function groupsHtml(fixed) {                          // fixed: {key: the built-in rows' HTML} of Each repo and Everyone, last
    return (RULE_PAGE.groups || []).map(g => `<div class="rr-grp" data-grp="${g.key}"><div class="rr-gh"><span class="rr-gt">${esc(g.title)}</span>`
      + `<span class="rr-gs">${esc(g.line)}</span></div>`
      + g.ranks.filter(r => r > 0).map(r => `<div class="rr-zone" data-rank="${r}"></div>`).join("")
      + `<div class="rr-fixed" data-fixed="${g.key}">${fixed[g.key] || ""}</div></div>`).join("");
  }

  // the whole list: rules in config order (lowest first), each row placed at the top of its zone as it comes; fallback:
  // the settings in Automation and Reviews, what "default" stands for until the check says it for each rule
  function field({rules, groups, errors, meant, fixed, fallback}) {
    const given = Object.fromEntries(Object.entries(fallback).map(([key, value]) => [key, {value, from: key === "review_level" ? "Settings › Reviews" : "Settings › Automation"}]));
    const box = document.createElement("div");
    const ranks = rules.map(rule => rank(rule.repo, rule.group || rule.author, groups));
    box.innerHTML = `<div id="ruleRows" data-slots="${ranks.join(",")}"><div class="rr-list">${groupsHtml(fixed)}</div>`
      + `<div class="rr-zone rr-new" data-rank="0"></div></div>`;
    rules.forEach((rule, i) => {
      const zone = box.querySelector(`[data-rank="${ranks[i]}"]`);
      zone.insertAdjacentHTML("afterbegin", row(rule, errors["rules." + i], meant[i], given));
    });
    return header() + box.innerHTML;
  }

  // the rows in config order: each zone from its bottom (the higher wins: it comes later), the zones in the order the
  // config had its kinds (data-slots), so a list drawn and read back is the same; then what is new, least specific first
  function lines(root = document) {
    const box = root.querySelector("#ruleRows");
    if (!box) return [];
    const zones = {};
    box.querySelectorAll(".rr-zone").forEach(zone => { zones[zone.dataset.rank] = [...zone.querySelectorAll(":scope > .ruleline")].reverse(); });
    const found = (box.dataset.slots ? box.dataset.slots.split(",") : []).map(rank => (zones[rank] || []).shift()).filter(Boolean);
    return found.concat(...Object.keys(zones).sort((a, b) => a - b).map(rank => zones[rank]));
  }

  // the rows as the list shows them, the most specific on top: Save's "rule 2" is the second (bin/settings/)
  function shown(root = document) { return [...root.querySelectorAll("#ruleRows .ruleline")]; }

  // a row whose words now make it another kind moves to the top of its zone: it wins over the others there. Not while
  // its author or a group's name is being typed (they move once the word is left); a picked word keeps the focus
  function place(groups, root = document) {
    const active = document.activeElement;
    if (active && active.matches('#groupRows [data-g="name"]')) return;
    lines(root).forEach(line => {
      if (line.contains(active) && active.matches('[data-q="who"]')) return;
      const now = rank(line.querySelector('[data-q="repo"]').value.trim(), line.querySelector('[data-q="who"]').value.trim(), groups);
      const zone = root.querySelector(`#ruleRows .rr-zone[data-rank="${now}"]`);
      if (!zone || line.parentElement === zone) return;
      zone.prepend(line); line.classList.add("rr-moved");
      if (line.contains(active)) active.focus();
    });
  }

  // what the check found (bin/settings/), on each rule it was sent (sent: their rows, in config order): amber under
  // it, or a plain "wins over"; and the value each "default" stands for. A row not sent (blank now) says nothing
  function found(result, sent) {
    const list = (sent.find(line => line.isConnected) || {closest: () => null}).closest("#ruleRows");
    shown(list ? list.parentElement : document).filter(line => !sent.includes(line)).forEach(line => {
      line.classList.remove("warn"); line.querySelector(".rr-found").textContent = "";
    });
    (result.rules || []).forEach((rule, i) => {
      const line = sent[i];
      if (!line || !line.isConnected) return;
      const amber = rule.findings.filter(f => f.kind !== "wins");
      line.classList.toggle("warn", !!amber.length);
      line.querySelector(".rr-found").innerHTML = amber.map(f => `<span class="rr-w">${ICON.warn} ${esc(f.text)}</span>`).join("")
        + rule.findings.filter(f => f.kind === "wins").map(f => `<span class="rr-note">${esc(f.text)}</span>`).join("");
      Object.entries(rule.defaults || {}).forEach(([key, given]) => {
        const word = line.querySelector(`[data-dd][data-q="${key}"]`), list = word ? dropdown.choices(word) : [];
        if (!list.some(c => c.value === "")) return;
        dropdown.setChoices(word, list.map(c => c.value === "" ? {...c, label: dflt(key, given)} : c));
        word.closest(".wp").title = given.from ? `default: from ${given.from}` : "default: it differs between the PRs it covers";
      });
    });
    sent.forEach(line => line.isConnected && wordPick.sync(line));
  }

  const repos = names => names.map(name => ({repo: "acme/" + name, name, host: "github.com"}));
  const SHOWN = {   // a gallery state's repos (those off), rules (lowest first) and what the check says of the switches
    mixed: {repos: repos(["api", "auth", "platform"]), off: [], told: null,
      rules: [{repo: "platform", review_level: "none"}, {group: "mobile", review_level: "full"},
        {group: "dotnet", review_level: "comments"}, {repo: "platform", group: "mobile", review_level: "full"},
        {repo: "auth", group: "dotnet", review_level: "comments"}]},
    switches: {repos: repos(["billing", "ops", "platform", "trading"]), off: ["trading"],   // mockups/rules-defaults A
      rules: [{repo: "platform", review_level: "none"}, {repo: "ops", review_level: "none"}],
      told: {repos: {ops: {on: "full", note: "the rule above wins for every ops PR"},
        platform: {on: "full", note: "the rule above wins for every platform PR"}}}},
  };
  const draw = (el, {refused, shown = "mixed"}) => {
    const {repos: watched, off, rules, told} = SHOWN[shown];
    const builtin = {auto: true, review_level: "full", auto_approve: false, suggest_conflicts: true, investigate_checks: true,
      repos: watched.map(r => ({repo: r.repo, name: r.name, on: !off.includes(r.name), off: false}))};
    ruleBuiltin.noted(told);
    el.innerHTML = `<div class="field rulesf">${field({rules, groups: {dotnet: ["d1"], mobile: ["b1"]}, errors: {}, meant: [],
      fixed: ruleBuiltin.rows(builtin), fallback: builtin})}<button type="button" class="rr-add">+ Add rule</button></div>`;
    ruleRepo.follow(el.querySelectorAll('[data-q="repo"]'), watched);
    lines(el).forEach(shape);
    found({rules: rules.map((rule, i) => ({defaults: {}, findings: shown === "mixed" && i === 3   // what the check says of them
      ? [{kind: "wins", text: 'wins over "In platform, PRs by anyone are Not reviewed" for mobile'}] : []}))}, lines(el));
    if (refused) {                                      // a rule of Authors held over Each repo, as ui/ruledrag/ shows it
      const line = el.querySelector('[data-rank="2"] .ruleline:last-child');
      line.classList.add("lifted");
      line.insertAdjacentHTML("beforeend", `<div class="rr-err">${esc(RULE_PAGE.refused["2>1"])}</div>`);
      el.querySelector('[data-grp="repo"] .rr-zone').insertAdjacentHTML("beforebegin", '<div class="rr-drop">can\'t drop here</div>');
    }
    wordPick.sync(el);
  };
  return Object.assign(part("rules", {draw, frame: "panel", states: {"the mockup's rules": {}, "a drag refused": {refused: true},
    "the switches last, one never deciding": {shown: "switches"}}}),
    {ICON, LEVELS, verb, row, shape, ruleOf, field, lines, shown, place, found});
})();
