// ---------- Settings › Automation: every step PR Watch takes by itself, in the order it happens ----------
// The maintainer, 2026-10-13: "those flow configs can be a separate tab on settings, enabling and disabling certain
// automated features that are default", and "this doesn't mean toggles should go away in My PRs/tickets". Mockup:
// dev/mockups/automation-tab/automation-tab.png. In three groups (Your tickets, Your PRs, Teammates' PRs), one row
// of the page's FIELDS table per switch ([key, label, kind, help, section]): the same keys the steppers of My tickets
// and My PRs turn (one state, two places). A row's name and help are its row in the switch table (ui/switchhelp/, from
// bin/settings/switchhelp.py): IDS lists the rows shown here, in order; this file writes no name and no help. A switch
// whose item has not shipped yet is not shown. mount(form): each group's head, before the row of its first key, each
// time Settings draws its form.
const automationSettings = (() => {
  const IDS = ["ticket_plan", "ticket_build", "ticket_full", "ask_reviewers", "finish_in_jira", "mine_review", "auto_fix",
    "auto_push", "post_every_reply", "ask_again", "auto_rebase", "solve_conflicts", "auto_merge", "auto_review",
    "auto_approve", "suggest_conflicts", "investigate_checks"];
  const FIELDS = IDS.map(id => switchHelp.row(id)).map(r => [r.key, r.name, "checkbox", `${r.short} ${r.on} Off: ${r.off}`, "automation"]);
  const GROUPS = [[FIELDS[0][0], "Your tickets"], ["auto_review.mine.on", "Your PRs"], [switchHelp.row("auto_review").key, "Teammates' PRs"]];
  const mount = form => GROUPS.forEach(([key, name]) => {
    const row = form.querySelector(`#sec_automation [data-key="${key}"]`);
    if (row) row.closest(".field").insertAdjacentHTML("beforebegin", `<div class="agroup">${name}</div>`);
  });
  return {IDS, FIELDS, mount};
})();
