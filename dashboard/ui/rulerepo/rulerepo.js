// ---------- a rule's repo dropdown (Settings → Rules) keeps the repo the rule means while the repos are edited: a rename
// shows at once and Save writes it; a repo no longer watched stays, in red, until the rule is repointed or removed ----------
const ruleRepo = (() => {
  const same = (a, b) => String(a || "").trim().toLowerCase() === String(b || "").trim().toLowerCase();

  // the watched repos ({repo, name, host}), name and host filled as prwatch.repo_entry does
  function watched(list, host) {
    return list.filter(r => r.repo).map(r => ({repo: r.repo, name: r.name || r.repo.split("/").pop(), host: r.host || host}));
  }

  // the repo a rule's text names, as prwatch.rule_repo matches it: short name, owner/name or host/owner/name, any case
  function named(text, repos) {
    return String(text || "").trim() ? repos.find(r => [r.name, r.repo, r.host + "/" + r.repo].some(k => same(k, text))) : undefined;
  }

  // what Save writes for a rule on that repo: its own text while that still names it, else the repo's short name now
  function value(given, repo) { return named(given, [repo]) ? String(given).trim() : repo.name; }

  // the repo a rule means ({repo: owner/name, "" any, or its text when it named none; value: its text}): drawn, the one
  // its text names; then the one it meant, by owner/name; a text that named none, a repo under its own name (an
  // added one), never a name being typed
  function meant(chosen, repos) {
    if (!chosen.value) return {repo: "", value: ""};
    const own = repos.filter(r => r.name === r.repo.split("/").pop());
    const found = !chosen.repo ? named(chosen.value, repos)
      : repos.find(r => same(r.repo, chosen.repo)) || (chosen.repo === chosen.value ? named(chosen.value, own) : undefined);
    return {repo: found ? found.repo : chosen.repo || chosen.value, value: chosen.value};
  }

  // what a drawn dropdown holds now ({repo, value}, as meant() takes it); a form drawn again unsaved keeps it
  function kept(select) {
    const now = select.selectedOptions[0];
    return {repo: now ? now.dataset.repo : "", value: select.value};
  }

  // the choices ({value, label, repo, gone}); given: the rule's text as drawn
  function options(given, chosen, repos) {
    const list = [{value: "", label: "Any repo", repo: ""}, ...repos.map(r => ({value: value(given, r), label: r.name, repo: r.repo}))];
    if (chosen.repo && !repos.some(r => r.repo === chosen.repo))
      list.push({value: chosen.value, label: `${chosen.value} (no longer watched)`, repo: chosen.repo, gone: true});
    return list;
  }

  // each dropdown (data-given: the rule's text as drawn; data-meant: its repo before the form was drawn again) from
  // the repos now, its choice on the repo it means
  function follow(selects, repos) {
    selects.forEach(select => {
      const given = select.dataset.given || "";
      const chosen = meant(select.options.length ? kept(select) : {repo: select.dataset.meant || "", value: given}, repos);
      const list = options(given, chosen, repos), drawn = JSON.stringify(list);
      if (select.dataset.drawn === drawn) return;     // a pick among the same choices: nothing to draw
      select.dataset.drawn = drawn;
      select.replaceChildren(...list.map(o => {
        const option = new Option(o.label, o.value, false, o.repo === chosen.repo);
        option.dataset.repo = o.repo;
        return option;
      }));
      const gone = list.some(o => o.gone);
      select.classList.toggle("unwatched", gone);
      select.title = gone ? `${chosen.value} is no longer watched: this rule applies to no PR until you pick a repo or remove it` : "";
    });
  }

  return {watched, named, value, meant, kept, options, follow};
})();
