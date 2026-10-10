// ---------- Settings' sidebar: under each section's name, what it holds now (the phone's list of sections too) ----------
// One line per section, from the form as edited: "every 1 min · 08:00–19:00", "build up to 3 points · 1 session at
// once". The page calls of(id, cfg, page) as you type (index.html: markNav); page: {value(key): the value in force
// (left out or empty: its default), timeText, rules: setup.RULES as sent, phone: the Phone switch is on}.
const settingsSummary = (() => {
  const n = (count, one) => `${count} ${one}${count === 1 ? "" : "s"}`;

  function of(id, cfg, {value, timeText, rules, phone}) {
    const every = (key, off) => { const v = Number(value(key)); return v === 0 ? off : "every " + timeText(v); };
    const from = value("working_hours.from"), to = value("working_hours.to");
    const hours = !value("working_hours.on") ? "working hours off" : from === to ? "all day" : `${from}–${to}`;
    const method = ((rules["auto_merge.method"] || {}).choices || []).find(([v]) => v === value("auto_merge.method"));
    return {
      general: [value("me"), value("github_host")].filter(Boolean).join(" · ") || "title, theme, GitHub login",
      checking: [every("check_interval", "manual"), hours].join(" · "),
      reviews: [value("auto_review.enabled") ? "automatic" : "manual only", value("auto_approve") ? "auto approve" : "manual approve"].join(" · "),
      mine: `Merge: ${(method || ["", "Squash"])[1]}`,
      tickets: `build up to ${n(Number(value("tickets.build_max_points")), "point")} · ${n(Number(value("tickets.at_once")), "session")} at once`,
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
