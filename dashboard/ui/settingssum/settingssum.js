// ---------- Settings' sidebar: under each section's name, what it holds now (the phone's list of sections too) ----------
// One line per section, from the form as edited: "1 min between checks · 08:00–19:00", "1 session at once". The page calls of(id, cfg, page) as you type (index.html: markNav); page: {value(key): the value in force
// (left out or empty: its default), timeText, rules: setup.RULES as sent, phone: the Phone switch is on}.
const settingsSummary = (() => {
  const n = (count, one) => `${count} ${one}${count === 1 ? "" : "s"}`;

  function of(id, cfg, {value, timeText, rules, phone}) {
    const every = (key, off, words = v => "every " + v) => { const v = Number(value(key)); return v === 0 ? off : words(timeText(v)); };
    const from = value("working_hours.from"), to = value("working_hours.to");
    const hours = !value("working_hours.on") ? "working hours off" : from === to ? "all day" : `${from}–${to}`;
    const level = ((rules.review_level || {}).choices || []).find(([v]) => v === value("review_level"));
    const method = ((rules["auto_merge.method"] || {}).choices || []).find(([v]) => v === value("auto_merge.method"));
    return {
      general: value("title") || "title, theme",
      github: [value("me"), value("github_host")].filter(Boolean).join(" · ") || "host, login",
      checking: [every("check_interval", "manual", v => v + " between checks"), hours].join(" · "),
      automation: `${automationSettings.FIELDS.filter(([key]) => value(key)).length} of ${automationSettings.FIELDS.length} on`,
      reviews: [(level || ["", "Default"])[1], `${value("auto_review.at_once.prs")} + ${value("auto_review.at_once.mine")} workers`].join(" · "),
      mine: `Merge: ${(method || ["", "Squash"])[1]}`,
      tickets: `${n(Number(value("tickets.at_once")), "session")} at once`,
      repos: [n(cfg.repos.length, "repo"), n(cfg.rules.length, "rule"), n(Object.keys(cfg.groups).length, "group")].join(" · "),
      jira: value("jira_site") ? String(value("jira_site")).replace(/^https?:\/\//, "") : "site, team, tickets folder",
      updates: [value("auto_update") ? "install automatically" : "ask first", every("update_check_interval", "no look by itself")].join(" · "),
      claude: value("session_list") ? "waiting PRs on" : "waiting PRs off",
      phone: phone ? "on" : "off",
      advanced: "state folder, LaunchAgent name, update branch",
    }[id] || "";
  }

  return {of};
})();
