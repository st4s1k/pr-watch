// ---------- Settings' list rows (groups, rules, repos): the rule Save applies to each (bin/listrules.py, sent with the
// config as rowRules), checked as you type. One mistake marks its own row: its rule under it, the control at fault red.
// What only Save can check (a folder, what gh reads) stays on its row until the row changes ----------
const rowCheck = (() => {
  const ROWS = ".rulesf, .ruleline, .gline, .rline";  // a row, and the Rules block for a problem with the whole list
  const say = (rule, ...values) => rule.rule.replace(/\{\}/g, () => values.shift());
  const fits = (rule, text) => new RegExp(rule.match, "u").test(text);   // "u": a character counts once, as in Python

  // a group as sent ([name, logins]): {text, at} or null; at: the control at fault (data-g)
  function group(name, logins, rules) {
    if (!fits(rules.group_name, name)) return {text: say(rules.group_name, name), at: "name"};
    const bad = logins.find(login => !fits(rules.group_login, login));
    if (bad !== undefined) return {text: say(rules.group_login, name, bad), at: "add"};
    return logins.length ? null : {text: say(rules.group_empty, name), at: "add"};
  }

  // a rule as sent, the number Save gives it (its place among the rules sent) and the groups: {text, at (data-q)} or null
  function rule(given, number, groups, rules) {
    if (given.author && given.group) return {text: say(rules.rule_both, number), at: "who"};
    if (given.group && !Object.prototype.hasOwnProperty.call(groups, given.group))
      return {text: say(rules.rule_group, number, given.group), at: "who"};
    if (given.author && !fits(rules.rule_login, given.author)) return {text: say(rules.rule_login, number, given.author), at: "who"};
    const unset = kind => !rules[kind].keys.some(key => key in given);
    if (unset("rule_sets")) return {text: say(rules.rule_sets, number), at: "review_level"};
    return unset("rule_where") ? {text: say(rules.rule_where, number), at: "repo"} : null;
  }

  // the watched repos as sent ({repo, name, host}, in order): {text, at (data-r)} or null each; a short name is
  // taken by the first row that has it
  function repos(list, rules) {
    const names = new Set();
    return list.map(({repo, name, host}) => {
      name = name || repo.split("/").pop();
      const problem = !fits(rules.repo, repo) ? {text: say(rules.repo), at: ""}
        : !fits(rules.repo_name, name) || names.has(name) ? {text: say(rules.repo_name), at: "name"}
        : host && !fits(rules.repo_host, host) ? {text: say(rules.repo_host), at: "host"} : null;
      names.add(name);
      return problem;
    });
  }

  function reads(row) {                                 // what a row holds now: its fields, its list's logins
    return [...row.querySelectorAll("input, select, [data-dd], [data-login]")]
      .map(el => el.dataset.login ?? (el.type === "checkbox" ? el.checked : el.value)).join("\n");
  }

  // the problem Save found with the row (its data-told) while the row reads as it was drawn; once it changes, gone
  // until the next Save
  function told(row) {
    if (!row.dataset.told) return "";
    if (row.dataset.toldAt === undefined) row.dataset.toldAt = reads(row);
    if (row.dataset.toldAt === reads(row)) return row.dataset.told;
    forget(row);
    return "";
  }
  function forget(row) { delete row.dataset.told; delete row.dataset.toldAt; }

  let errIds = 0;
  // the row's problem in the line under it and its control red (aria-invalid, described by that line); "": none
  function mark(row, text, control) {
    let err = row.querySelector(":scope > .err");
    if (!err && text) {
      err = Object.assign(document.createElement("div"), {className: "err", id: "rowerr" + ++errIds});
      row.append(err);
    }
    if (err) { err.textContent = text; err.hidden = !text; }
    row.classList.toggle("bad", !!text);
    row.querySelectorAll("input.bad, select.bad, [data-dd].bad").forEach(el => {
      if (el.closest(ROWS) === row) { el.classList.remove("bad"); el.removeAttribute("aria-invalid"); }
    });
    if (!text || !control) return;
    control.classList.add("bad"); control.setAttribute("aria-invalid", "true");
    if (!control.hasAttribute("aria-describedby")) control.setAttribute("aria-describedby", err.id);
  }

  // the row's problem as you type, else Save's while the row reads as drawn; attr: its controls' attribute (data-g,
  // data-q, data-r); at(text): the control a problem Save told is about
  function show(row, problem, attr, at = () => "") {
    const saved = told(row), text = problem ? problem.text : saved, where = problem ? problem.at : text && at(text);   // told first: its row as drawn
    mark(row, text, where ? row.querySelector(`[${attr}="${where}"]`) : null);
  }

  return {group, rule, repos, mark, show, forget};
})();
