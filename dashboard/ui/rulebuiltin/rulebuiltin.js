// ---------- Settings → Rules, the built-in rules: the dashboard's switches (Settings › Automation) and Settings › Reviews as the lowest rule
// of their kind, that cannot be removed or dragged (a lock, no ×, where the switch lives on the right). Each answers
// the one question every rule does, how these PRs are reviewed: a repo's at the bottom of Each repo ("In trading, PRs
// are reviewed only when you ask" while its Auto review is off), Everyone's the very last (the Automatic review switch
// and Settings › Reviews: off is Only when you ask). Each word is bound to its switch or field in the form: a pick
// here flips it there and the other way round, as both are one setting (Save writes it). One that never decides says
// so in amber, from the check (noted()). esc: common.js; rulesList: ui/rules/; dropOpen: ui/dropdown/ ----------
const ruleBuiltin = (() => {
  const ASK = "ask";
  const FIELDS = {auto: "f_auto_review_on", review_level: "f_review_level", auto_approve: "f_auto_approve_on",
    suggest_conflicts: "f_suggest_conflicts_on", investigate_checks: "f_investigate_checks_on"};
  let told = {repos: {}, everyone: {}}, drawn = null;   // the check's last word on them (bin/settings/ builtins());
                                                        // the last redraw()'s arguments, noted() draws with them

  const answer = level => rulesList.LEVELS.find(([value]) => value === level) || [level, level];   // a word's choice
  const asked = level => level === "none" ? "none" : ASK;   // a switch off: Only when you ask, but where PRs are Not reviewed
  function fixed(body, note, source) {
    return `<div class="rr-row fixed">${rulesList.ICON.lock}<span class="rr-s">${body}${note ? `<span class="rr-lost">${esc(note)}</span>` : ""}</span>`
      + `<span class="rr-src">${esc(source)}</span></div>`;
  }
  function word(bound, value, choices, label, off) {
    return wordPick.select({value, choices, label, attrs: ` data-b="${esc(bound)}"${off ? " disabled" : ""}`});
  }

  // state: {auto, review_level, auto_approve, suggest_conflicts, investigate_checks, repos: [{repo, name, on, off}]}
  // (off: its switch is greyed, as while Automatic review is off for all) -> {repo, everyone}: the rows' HTML
  function rows(state) {
    const words = RULE_PAGE.words, everyone = state.auto ? state.review_level : asked(state.review_level);
    const repo = r => {
      const its = told.repos[r.name] || {}, given = its.on || everyone, level = r.on ? given : asked(given);
      return fixed(`In <b>${esc(r.name)}</b>, PRs <span class="rr-verb">${rulesList.verb(level)}</span> `
        + word("repo:" + r.repo, r.on ? "on" : "off", [["on", ...answer(given).slice(1)], ["off", ...answer(asked(given)).slice(1)]],
          `How ${r.name}'s PRs are reviewed: its Auto review`, r.off), its.note, `Repos switch ${r.on ? "on" : "off"}`);
    };
    return {
      repo: state.repos.map(repo).join(""),
      everyone: fixed(`PRs <span class="rr-verb">${rulesList.verb(everyone)}</span> `
        + word("level", everyone, rulesList.LEVELS, "How PRs are reviewed")
        + Object.keys(words).map(key => ` <span class="rr-opt">· ${esc(words[key][0])} `   // wraps with its word
          + word(key, state[key] ? "on" : "off", [["on", words[key][1]], ["off", words[key][2]]], words[key][3]) + "</span>").join(""),
        (told.everyone || {}).note, "Automatic review switch · Settings › Automation"),
    };
  }

  // the state from the form: lines(): the watched repos' rows in Repos; fallback(key): a field's default when empty
  function read(lines, fallback) {
    const field = key => document.getElementById(FIELDS[key]);
    const on = key => field(key) ? field(key).checked : !!fallback(key + ".on");
    return {auto: field("auto") ? field("auto").checked : fallback("auto_review.on") !== false,
      review_level: (field("review_level") && field("review_level").value) || fallback("review_level") || "comments",
      auto_approve: on("auto_approve"), suggest_conflicts: on("suggest_conflicts"), investigate_checks: on("investigate_checks"),
      repos: lines().map(line => {
        const box = line.querySelector('[data-r="auto_review"]');
        return {repo: line.dataset.repo, name: line.querySelector('[data-r="name"]').value.trim() || line.dataset.repo.split("/").pop(),
          on: box.checked, off: box.disabled};
      })};
  }

  // a switch or field takes a value, and tells the form as a click there would (change: its own listeners)
  function set(control, value) {
    if (!control) return;
    if (control.type === "checkbox") control.checked = value;
    else if (control.matches("[data-dd]")) dropdown.set(control, value);   // a box shows it too (ui/dropdown/)
    else control.value = value;
    ["change", "input"].forEach(type => control.dispatchEvent(new Event(type, {bubbles: true})));
  }

  // a pick on a built-in word: its switch or field takes it. Everyone's answer: Only when you ask turns Automatic
  // review off (and a review may do Comments only, as Not reviewed stays Not reviewed with the switch off); another
  // turns it on and is what a review may do
  function pick(word, lines) {
    const bound = word.dataset.b, value = word.value;
    if (bound.startsWith("repo:")) {
      const line = lines().find(row => row.dataset.repo === bound.slice(5));
      set(line && line.querySelector('[data-r="auto_review"]'), value === "on");
    } else if (bound === "level") {
      const level = document.getElementById(FIELDS.review_level);
      if (value !== ASK || level && level.value === "none") set(level, value === ASK ? "comments" : value);
      set(document.getElementById(FIELDS.auto), value !== ASK);
    } else set(document.getElementById(FIELDS[bound]), value === "on");
  }

  // the built-in rows drawn again from the form as it is now (a switch flipped there, a repo added or renamed)
  function redraw(root, lines, fallback) {
    drawn = [root, lines, fallback];
    const html = rows(read(lines, fallback));
    Object.entries(html).forEach(([key, text]) => {
      const box = root.querySelector(`[data-fixed="${key}"]`);
      if (!box || box.dataset.drawn === text) return;
      const focused = box.contains(document.activeElement) ? document.activeElement.dataset.b : null;   // a pick here
      const listed = box.contains(dropOpen.control());   // its list open: open again on the word drawn anew
      box.innerHTML = text; box.dataset.drawn = text; wordPick.sync(box);
      const twin = focused && [...box.querySelectorAll("[data-b]")].find(word => word.dataset.b === focused);
      if (twin) twin.focus();
      if (twin && listed) dropOpen.show(twin);
    });
  }

  // what the check says of them: each repo's answer while on, and the note of one that never decides, drawn at once
  function noted(builtins) {
    told = {repos: {}, everyone: {}, ...(builtins || {})};
    if (drawn && drawn[0].isConnected) redraw(...drawn);
  }

  return {rows, read, pick, redraw, noted};
})();
