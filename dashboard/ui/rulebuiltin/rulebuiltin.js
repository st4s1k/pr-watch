// ---------- Settings → Rules, the built-in rules: the dashboard's switches and Settings › Reviews as rules that cannot
// be removed or dragged (a lock, no ×, where the switch lives on the right). Each word is bound to its switch or field
// in the form: a pick here flips it there and the other way round, as both are one setting (Save writes it). Each
// repo: its Auto review (its line in Repos); Everyone: Automatic review, then what a review may do. esc: common.js;
// rulesList.ICON: ui/rules/ ----------
const ruleBuiltin = (() => {
  const ONOFF = [["on", "on"], ["off", "off"]];
  const FIELDS = {auto: "f_auto_review_enabled", review_level: "f_review_level", auto_approve: "f_auto_approve",
    suggest_conflicts: "f_suggest_conflicts", investigate_checks: "f_investigate_checks"};

  function fixed(body, source) {
    return `<div class="rr-row fixed">${rulesList.ICON.lock}<span class="rr-s">${body}</span><span class="rr-src">${esc(source)}</span></div>`;
  }
  function word(bound, value, choices, label, off) {
    return wordPick.select({value, choices, label, attrs: ` data-b="${esc(bound)}"${off ? " disabled" : ""}`});
  }

  // state: {auto, review_level, auto_approve, suggest_conflicts, investigate_checks, repos: [{repo, name, on, off}]}
  // (off: its switch is greyed, as while Automatic review is off for all) -> {repo, everyone}: the rows' HTML
  function rows(state) {
    const words = RULE_PAGE.words;
    return {
      repo: state.repos.map(r => fixed(`In <b>${esc(r.name)}</b>, Auto review `
        + word("repo:" + r.repo, r.on ? "on" : "off", ONOFF, `Auto review in ${r.name}`, r.off), "Repos switch")).join(""),
      everyone: fixed(`Automatic review is ${word("auto", state.auto ? "on" : "off", ONOFF, "Automatic review")}`, "Automatic review switch")
        + fixed(`Reviews are ${word("review_level", state.review_level, RULE_PAGE.levels, "What a review may do")}`
          + Object.keys(words).map(key => `<span class="rr-opt"> · ${esc(words[key][0])} `   // wraps with its word
            + word(key, state[key] ? "on" : "off", [["on", words[key][1]], ["off", words[key][2]]], words[key][3]) + "</span>").join(""), "Settings › Reviews"),
    };
  }

  // the state from the form: lines(): the watched repos' rows in Repos; fallback(key): a field's default when empty
  function read(lines, fallback) {
    const field = key => document.getElementById(FIELDS[key]);
    const on = key => field(key) ? field(key).checked : !!fallback(key);
    return {auto: field("auto") ? field("auto").checked : fallback("auto_review.enabled") !== false,
      review_level: (field("review_level") && field("review_level").value) || fallback("review_level") || "full",
      auto_approve: on("auto_approve"), suggest_conflicts: on("suggest_conflicts"), investigate_checks: on("investigate_checks"),
      repos: lines().map(line => {
        const box = line.querySelector('[data-r="auto_review"]');
        return {repo: line.dataset.repo, name: line.querySelector('[data-r="name"]').value.trim() || line.dataset.repo.split("/").pop(),
          on: box.checked, off: box.disabled};
      })};
  }

  // a pick on a built-in word: its switch or field takes it, and tells the form as a click there would
  function pick(select, lines) {
    const bound = select.dataset.b, value = select.value;
    const control = bound.startsWith("repo:")
      ? (lines().find(line => line.dataset.repo === bound.slice(5)) || {querySelector: () => null}).querySelector('[data-r="auto_review"]')
      : document.getElementById(FIELDS[bound]);
    if (!control) return;
    if (control.type === "checkbox") control.checked = value === "on"; else control.value = value;
    ["change", "input"].forEach(type => control.dispatchEvent(new Event(type, {bubbles: true})));   // change: its own
  }

  // the built-in rows drawn again from the form as it is now (a switch flipped there, a repo added or renamed)
  function redraw(root, lines, fallback) {
    const html = rows(read(lines, fallback));
    Object.entries(html).forEach(([key, text]) => {
      const box = root.querySelector(`[data-fixed="${key}"]`);
      if (!box || box.dataset.drawn === text) return;
      const focused = box.contains(document.activeElement) ? document.activeElement.dataset.b : null;   // a pick here
      box.innerHTML = text; box.dataset.drawn = text; wordPick.sync(box);
      if (focused) [...box.querySelectorAll("[data-b]")].find(select => select.dataset.b === focused)?.focus();
    });
  }

  return {rows, read, pick, redraw};
})();
