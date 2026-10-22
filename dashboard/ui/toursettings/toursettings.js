// ---------- the tour's Settings chapter: ⚙, each section's heading and every setting in it, then Search, the foot, Save ----------
// The maintainer (2026-10-09): "the settings tour doesn't cover everything", then "go, queue them" to "every setting
// gets a stop, in the order shown on screen". A section's stops follow what it draws, top to bottom: its fields in
// FIELDS' order (the theme after the title), then its own parts (index.html: drawConfig). A new setting needs its stop
// here: the tour's test fails without one. Then the frame in reading order: Search at the top, the sidebar's foot, the
// Save bar at the bottom. settings: the section it opens at, or a part of the frame; the rest of a stop's shape is in
// ui/tourchapters/, which takes this chapter as its fourth.
const tourSettingsChapter = (() => {
  const field = key => `.field:has(#f_${key.replace(/\./g, "_")})`;   // a setting of FIELDS, by its key
  const group = key => `#ruleRows .rr-grp[data-grp="${key}"]`;          // a group of the rules list (bin/settings/ GROUPS)
  const section = (id, title, text, settings) => [{settings: id, at: [`#sh_${id}`, `#sec_${id} > .secsub`], title, text},
    ...settings.map(([at, title, text]) => ({settings: id, at, title, text}))];

  return {id: "settings", name: "Settings", stops: [
    {at: "#gearBtn", title: "Settings.", text: "Every setting, one at a time. Next opens it, and the tour saves nothing."},
    // open at these stops only, at their section; closed again when the tour leaves them
    {settings: "list", phone: true, at: ['#cfgNav [data-sec="general"]', '#cfgNav [data-sec="checking"]'], title: "The sections.", text: "Tap a section to open it. ‹ Settings goes back to the list."},
    ...section("general", "General.", "Your name, the theme, the motion and how long merged PRs stay.", [
      [field("title"), "Title.", "The name on this page, the notifications and the Mac app."],
      ["#themeField", "Theme.", "How every page looks, here and on your phone. Kept after a restart."],
      ["#motionField", "Reduce animations.", "Stills every moving part. Not set, it follows macOS's Reduce motion."],
      [field("merged_keep"), "Merged PRs stay for.", "How long a merged PR stays on the page. Off: it leaves at once."]]),
    ...section("github", "GitHub.", "Your GitHub host, your login, and a check of what PR Watch reads.", [
      [field("github_host"), "GitHub host.", "The GitHub your repos live on: github.com or your Enterprise host."],
      [field("me"), "Your login.", "The account gh is logged in as. Save checks it, so reviews post as you."],
      ["#checkField", "Check GitHub access.", "Reads each repo and your login from GitHub. Saves nothing."]]),
    ...section("checking", "Checking.", "How often it reads GitHub, your working hours and when it notifies you.", [
      [field("check_interval"), "Check PRs every.", "How often it reads your PRs on GitHub. Manual: only when you press Check now."],
      [field("working_hours.on"), "Working hours.", "On, checks slow down and reviews wait outside your hours. Off: always working."],
      [field("working_hours.from"), "Working hours from.", "When your working day starts, in local time, 24 h (HH:MM)."],
      [field("working_hours.to"), "Working hours to.", "When it ends. Across midnight works; the same time twice means all day."],
      [field("after_hours_interval"), "Outside the hours.", "How often it checks outside your hours. No notifications then, only a critical error."],
      [field("notifications"), "Notifications.", "A Mac notification for each new PR event and each error."],
      [field("errors.still_failing_minutes"), "Still failing after.", "How long before an error that goes on notifies again. 0: it never repeats."]]),
    ...section("automation", "Automation.", "Each step PR Watch takes by itself. Turn one off to do it by hand.", [
      [field("tickets.auto_plan"), "Plan by itself.", "Your To Do tickets get a session that writes a plan."],
      [field("tickets.auto_build"), "Build by itself.", "A ready plan is built, with a test per criterion and a PR."],
      [field("tickets.ask_reviewers"), "Ask for reviewers.", "A ready PR nobody was asked on gets one recent reviewer, in turn."],
      [field("tickets.finish_in_jira"), "Finish in Jira.", "After a merge, the session writes the QA note."],
      [field("auto_review.mine.on"), "Private review.", "Each new PR and push of yours gets a private review."],
      [field("auto_fix.on"), "Fix.", "Findings, comments and failing checks go to the PR's session to fix."],
      [field("auto_push.on"), "Push the fixes.", "The fixes go up once the review has read them."],
      [field("post_every_reply.on"), "Post every reply.", "Your session's replies that change nothing go up by themselves too."],
      [field("ask_again.on"), "Ask again after fixes.", "A push that loses someone's approval asks them to review again."],
      [field("auto_rebase.on"), "Rebase when main moves.", "A PR that falls behind main is rebased and pushed."],
      [field("solve_conflicts.on"), "Solve conflicts.", "A conflict with main goes to the PR's session by itself."],
      [field("auto_merge.on"), "Merge when approved.", "An approved PR with green checks and nothing open is merged."],
      [field("auto_review.enabled"), "Automatic review.", "On, Claude reviews teammates' new PRs and pushes by itself. Off: you only get notified."],
      [field("auto_approve"), "Approve when clear.", "On, a review with nothing outstanding approves by itself. Off: you press Approve."],
      [field("suggest_conflicts"), "Suggest conflict fixes.", "A PR in conflict with main gets one comment on how to resolve it."],
      [field("investigate_checks"), "Look into checks.", "A failing check gets a short pass: what failed, why, and a suggested fix."]]),
    ...section("reviews", "Reviews.", "What a review may do, its limits and its model.", [
      [field("review_level"), "What reviews may do.", "Comments only by default. Full review may approve. Rules set it per repo or person."],
      [field("auto_review.max_lines"), "Auto review up to.", "A PR with more lines only notifies you. Empty: no limit."],
      [field("auto_review.max_per_day"), "Auto reviews per day.", "After this many in a day, events only notify you. Empty: no limit."],
      [field("auto_review.quiet_minutes"), "Wait while author answers.", "A review waits while the author works through your comments, so it runs once."],
      [field("auto_review.max_wait"), "Goes first after waiting.", "A big PR goes first once it waited this long. Off: smallest first."],
      [field("auto_review.at_once.prs"), "PR review workers.", "How many of others' PRs are reviewed side by side, 1 to 8."],
      [field("auto_review.at_once.mine"), "My PRs workers.", "How many of your own PRs are reviewed side by side, 1 to 8."],
      [field("auto_review.when_busy"), "When workers are busy.", "What Review now does when every worker is busy. Ask each time is the default."],
      [field("auto_review.background"), "Review in the background.", "Reviews run in Claude Code sessions in tmux, one per worker."],
      [field("auto_review.session_minutes"), "Time limit per pass.", "A review still running after this is stopped, and its lock comes off."],
      [field("auto_review.stay_open_minutes"), "Open for questions.", "After its pass, a session stays open this long for your questions."],
      [["#modelField > .name", "#modelField > .help", "#modelField .mrow"], "Model per review.",   // its first row: all of
        "Each session's model and effort, as /model lists them."]]),             // them, taller than a phone
    ...section("usage", "Usage.", "Your plan's use, and PR Watch's share.", [
      [field("usage.read"), "Read your plan.", "Shows your plan's use and PR Watch's share. Asks first, keeps only numbers."],
      ["#sec_usage .ulimits", "Limit PR Watch.", "Caps PR Watch's share; stops near your plan's end."]]),
    ...section("mine", "My PRs.", "How Merge merges your own PRs.", [
      [field("auto_merge.method"), "Merge my PRs with.", "How Merge merges your approved, green PRs: Squash, Merge commit or Rebase."]]),
    ...section("tickets", "Tickets.", "Your instructions, Jira moves, testing statuses and sessions at once.", [
      ["#instrField", "Your instructions.", "Your own files, skills and text, on top of PR Watch's own skill."],
      ["#jiraMovesField", "Jira moves.", "Each point of the work moves the ticket in Jira, by itself or asked."],
      [field("tickets.testing_statuses"), "Testing statuses.", "A ticket of yours in these stays yours, whoever tests it."],
      [field("tickets.at_once"), "Sessions at once.", "How many tickets PR Watch plans or builds at the same time, 1 to 4."],
      ["#mySessionField", "Start in my session.", "Pick a skill: a ticket's ⋯ menu then opens your own session with it."]]),
    ...section("repos", "Repos & rules.", "The repos you watch, the ones reviews read, and the rules for each PR.", [
      ["#repoField", "Repos.", "The repos whose PRs you review. Each has its own Auto review switch."],
      [field("reference_repos"), "Reference repos.", "Local git folders reviews read for decisions and contracts, one per line."],
      ["#rulesField > .rr-head:not(.gh)", "Rules.", "Each rule says how some PRs are reviewed. The higher rule wins."],
      [group("pair"), "Repo + author.", "An author or a group, in one repo. It wins over every rule below."],
      [group("authors"), "Authors.", "A rule for a login or a group, in every repo. A login wins."],
      [group("repo"), "Each repo.", "A rule for one repo. Its Auto review switch is the lowest rule here."],
      [group("everyone"), "Everyone.", "The fallback for every PR: Automatic review and the settings in Reviews."],
      ["#addRule", "Add rule.", "Adds a rule. Pick its words, and it moves to its group."],
      ["#ruleGrid", "Effective settings.", "The result of the rules, for every repo and author."],
      [["#rulesField > .rr-head.gh", "#groupRows", "#addGroup"], "Groups.", "A name for a list of authors. Any rule can use it."]]),
    ...section("jira", "Jira.", "Where Claude reads your Jira tickets and keeps its notes on them.", [
      [field("jira_site"), "Jira site.", "Your Jira's address, for the review skills to read tickets."],
      [field("jira_team"), "Jira team.", "Your team's value in the ticket's Team field. Optional."],
      [field("tickets_dir"), "Tickets folder.", "Where Claude keeps its notes on each ticket and its review records."]]),
    ...section("updates", "Updates.", "How new releases of PR Watch come in.", [
      [field("auto_update"), "Install updates automatically.", "A new release installs by itself when safe. Off: it waits for Update."],
      [field("update_beta"), "Beta updates.", "Each version as soon as it is built, before its full tests ran."],
      [field("update_show_whats_new"), "Show What's new.", "Opens the list of changes once after each update. Off: a short note."],
      [field("update_check_interval"), "Look for updates every.", "How often it looks for a new release. Off: only Check for updates."]]),
    ...section("claude", "Claude Code.", "What a Claude session you open yourself gets from PR Watch.", [
      [field("session_list"), "Show waiting PRs.", "A Claude session you open in a watched repo starts with your waiting PRs."],
      ["#permField", "Permission rules.", "They let Claude in auto mode change PR Watch's switches for you."]]),
    ...section("phone", "Phone.", "Your PRs and their buttons on your phone, on the same Wi-Fi.", [
      ["#phoneField", "Open on your phone.", "On, your phone opens this page on the same Wi-Fi. Nothing goes online."]]),
    ...section("advanced", "Advanced.", "The state folder, the watcher's name and the update branch. You rarely need these.", [
      [field("state_dir"), "State folder.", "Where PR Watch keeps its logs and review state. A new one starts empty."],
      [field("label"), "LaunchAgent name.", "The watcher's name in macOS. Change it only to run a second copy."],
      [field("update_branch"), "Update from branch.", "The branch releases come from. Empty: the branch this copy tracks."]]),
    {settings: "search", at: "#cfgSearch", title: "Search.", text: "Type to find a setting by its name or its help. Escape clears it."},
    {settings: "foot", at: "#cfgFoot", title: "Tour, setup, Uninstall.", text: "This tour, the guided setup again, and Uninstall, which asks first."},
    {settings: "foot", at: "#cfgFoot", title: "Optional extras.", text: "Re-run setup › Extras installs ticket-workflow and the ticket board."},
    {settings: "foot", at: "#cfgFoot", title: "How it works.", text: "Each skill in Extras shows its steps, read from its own file."},
    {settings: "save", at: "#cfgActions", title: "Save.", text: "Save shows here after a change. Settings stays open after it."},
  ]};
})();
