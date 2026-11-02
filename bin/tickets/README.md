# tickets

My tickets: the Jira tickets assigned to you, done or not, for the dashboard's My tickets tab
(`dashboard/ui/mytickets/`). It reads Jira at each check of the watcher, in a process of its own the check
never waits for (`bin/ticketread.py`, which then sorts a story's unassigned subtasks: `triage.py`), one read at a time, and at once when the tab opens with a read older than one
check. It keeps one read in the state folder; the tab draws what it read. Start on a
To Do ticket starts PR Watch's own Claude session on it (`start.py`); at each point of its work (it started, its PR opened or
merged, a story's last subtask merged) the next check moves the ticket in Jira, or asks, as Settings › Tickets › Jira
moves says (`jiramoves.py`, `move.py`), and assigns the subtask of an untouched story that is yours (`triage.py`): its only writes to Jira. A click on the row of a ticket that session holds opens its card
(`card.py`): you answer its question there (`answer.py`; a round of questions keeps each with its recommended answer in `questions`, `work.py`; you Accept, write your own or Accept all, kept as `marks` until the last has an answer, then one message for the round: `answerround.py`), a story's session's questions under its subtasks' keys too
(`storywork.py`), pick a choice of Claude Code's own question dialog open in its window (`dialog.py`, `dialogpick.py`),
and stop it (`stop.py`). My tickets' flow does Start, Build
it by itself, and asks the repo's reviewers when GitHub asked nobody, each while its switch is on (`flow.py`; all off by default). Your instructions,
Settings › Tickets' list of your own files, skills and texts (`instructions.py`), come on top of its skill at each
start (`extraprompt.py`: the one module that builds that extra prompt, so Fix can take the same list later), and a
private review of the PR that session made reads them first (`rules.py`). Start in
my session, a row's ⋯ menu item once Settings › Tickets names your skill, opens your own session on the ticket with it
and claims the ticket, so PR Watch keeps off it (`mysession.py`). A story's opened card lists everyone's comments on it and on each subtask, drawn as a thread, read
from Jira when the card opens (`jiracomments.py`, `GET /api/tickets/comments`; `dashboard/ui/jiracomments/`).

Only with a Jira login: the site in Settings › Jira (`jira_site`), the email and the token in
`~/.config/jira/credentials`. Without one the tab says "Connect Jira to see your tickets." and reads nothing.

## What it takes

- From core: `core.jira` through the host (`login`, `call`; the fake in tests), `core.files` (files written whole),
  `core.clock` (stamps, "14:41", "Tue 14 Oct"), `core.log` (`one_line`).
- From settings: `AUTO_DEFAULTS` (a review pass's stay-open time, when the config has none).
- From the host: `check` (after each check of the watcher), `jira` (the reads, the move once a session starts, and the
  look before the push), `github` (`gh`: the branches on origin, and whether a subtask's PR is over), `log`
  (actions.log: Start, Build it, the move, a session that ended or whose PR merged, a stop before the push, the next
  subtask), `report` /
  `recovered` (the Errors panel, sources "Jira" and "My tickets").
- From the dashboard, for the tab: `on(config)`, who is on each ticket from its side, `{key: {kind: what}}`: `"pr":
  {repo, number}` for your PR that names the key, `"session": its name` for a Claude session of yours on it,
  `"work": the folder's key` for your WORK.md in the tickets folder, `"teammate": {repo, number, author}` for a
  teammate's open PR that names it (`dashboard/mytickets.py`); `"pr"` also says whether it is a draft.
- From the dashboard, for a start: `acts` (`start.Acts`, `bin/ticketstart.py`'s `ACTS`): `launch(config, story)`
  starts the story's session in a process of its own; `process(config, record)` says whether its session has a live
  process (`settle.py` ends a "started" record over 2 minutes old with none, in the sweep and in Resume); `tell(config, record, text, once="")` sends it a message through
  the one door (Build it, and your answer on the card: `once` its mark, so it arrives once: `bin/reviews/tell.py`); `ended(config, record)` says how its session ended, `""` while it
  runs; `close(config, record, why)` ends it, for the story's next subtask or Stop on the card; `mine(config, key,
  repo, name, prompt)` opens your own session on the ticket for Start in my session, in your folder of the repo, and
  gives `{session, name, tmux, where}`; `runs(record)` says whether that session's window still runs, for the row's
  menu (`bin/ticketmine.py`); `prompted(record)` says whether Claude Code's list shows the record's session waiting on
  a prompt in its window (`bin/promptwait.py`), for the row; `dialog(record)` gives Claude Code's own question dialog
  open in its window, read from its transcript (`open_dialog()`), and `press(record, keys)` presses keys there, a
  choice of that dialog (`core/paneinput.py`).
- From the watcher: `bin/ticketstart.py`'s `register(host)` hooks `follow` to `check` with `on` (`bin/ticketfacts.py`)
  and `acts`, so a story's next subtask starts without the tab open, and `facts` (`flow.Facts`, `bin/tickets/ticketflow.py`):
  `working(config)`, inside the working hours now.

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `settings`: its block of config.json, `tickets` (`flow.DEFAULTS`); hooks `check`: Jira read in a process of its own (`read.at_check()`), then at the first check after a read that worked the branches on origin that name its tickets (`branches.py`), and the reminders of the states that wait for you (`reminders.py`); `automode.register()`: save.done (`saved`: a flip of Fully automatic reaches the tickets that follow it) and check (`carry`: Start's last choice from before the switch becomes the switch once) |
| `routes(host, on, acts)` | the tab's addresses, `GET /api/tickets` (the kept read's words), `POST /api/tickets/read` (Jira read first when due: the tab opened), `POST /api/tickets/start` and `POST /api/tickets/build` (`{"key"}`: Start or Resume, Build it), `POST /api/tickets/answer` (`{"key", "text"}`: Send on the card), `POST /api/tickets/mark` (`{"key", "marks": [{"n", "accept" | "text" | "clear"}]}`: Accept, Write your own, Accept all; the round goes as one message with the last answer), `POST /api/tickets/stop` (`{"key"}`: Stop on the card), `POST /api/tickets/choose` (`{"key", "id", "question", "choice"}`: a choice of the dialog in its window, `dialogpick.py`) and `POST /api/tickets/mine` (`{"key"}`: Start in my session, on the Mac only); `GET /api/tickets/jiramoves` (`{names, projects, at, rows}`: Settings › Tickets › Jira moves, the project's statuses and each point's `{status, how}`), `POST …/jiramoves/read` (the statuses read again) and `POST /api/tickets/jiramove` (`{"key", "point", "yes"}`: Move or Not now on a row's question, `move.answer()`); `GET /api/tickets/groups` (`?keys=A-1,B-2`: `{ok, login, tickets}`, one group per key asked and per story whose session runs: `{key, story, title, url, now, card, running}`, `groups.py`; My PRs groups its PRs by them); `GET /api/tickets/comments` (`{"key"}`: everyone's comments on the story and its subtasks, oldest first, `{ok, rows}` or `{ok, message}`, `jiracomments.py`); `GET /api/map` (`?repo=api&number=109`: a PR's kept states for the state map, `{ok, pr, ticket, story, prs, done, now, toGo, keptFrom}`, or 404 with none kept, `statemap.py`); each `{ok, message, answer}`. Your instructions: `GET /api/tickets/instructions` (`{items, repos, skills, mine}`), `POST …/add` (`{kind, where, value}`), `…/edit` (`{id, where, value}`), `…/remove` (`{id}`) and `…/mine` (`{skill}`: Start in my session's, `""` for none), each `{ok, message}` and the list |
| `TABLES` | the state tables it keeps (session, step, pr, question, jira: `states.py`, `prstates.py`, `flowtables.py`), each with its time limits, next steps and the GitHub or Jira facts each state allows | `bin/statesctl.py` |
| `keep_pr_states(state_dir, cards, checked)` | My PRs' cards' turn (`dashboard/mine.py`): each PR's state made of its card's facts and kept when it changed, with the time of its check or of the fact (`prkeep.py`); hooks `check` too: a PR the merged read has merged moves to Merged; a Merged move names its ticket and the ticket's other open PRs ("waits for ..."). Never raises |
| `answer(host, state_dir, on, acts, fresh)` | the tab's answer (`view.py`): `{login, note, stale, refused, count, points, groups}`; a row's `now`, `button`, `card` (`card.py`, or null: a click opens Jira) and `menu`, its ⋯ menu: Start in my session, or Open terminal while the session it opened runs (`mysession.menus()`); while Plan is on, the tickets it starts next say "Queued · 1st" (`autoplan.queued()`) |
| `follow(host, state_dir, on, acts, facts)` | after each check, with a Jira login: the sessions that ended (`start.sweep()`), then each story done with its ticket (its PR open, merged or closed, or it left you) starts the next subtask that waits (`subtasks.py`, `order.py`, `prs.py`); then each merged ticket's session is told to finish the delivery (`finish.py`), then each session whose PR merged ends after the stay-open time (`mergedend.py`); then each ticket's sessions in the other watched repos its plan names start, end and keep their PRs' order (`parts.py`); then the Jira moves (`move.follow()`); then My tickets' flow inside the working hours, Build, Ask for reviewers, then Plan (`autobuild.py`, `reviewers.py`, `autoplan.py`). Never raises: each step that breaks goes to the Errors panel on its own |
| `before_push(host, state_dir, key)` | before the push (`pr-watch-ctl.sh step <KEY> pr`): raises `Left` when the ticket left you since its start, reassigned, Done or out of its sprint (`left.py`) |
| `step(state_dir, key, name, at)` | PR Watch's own session on a ticket starts a step: `read`, `plan`, `planned` (the plan is written, it waits for Build it), `build`, `test`, `pr`, `done` (the delivery after the merge is finished: `work.py`; `pr-watch-ctl.sh step`, `bin/ticketctl.py`). An open question stays: only your answer or `unask()` takes it |
| `ask(state_dir, key, question, at)` | that session asks you one question and waits (`pr-watch-ctl.sh ask`) |
| `unask(state_dir, key, why, at)` | that session takes back its open question, answered elsewhere (`pr-watch-ctl.sh unask`): it goes from the card, and `actions.log` says "<KEY> took back its question: <why>". `ValueError` with no open question |
| `question(state_dir, key, role, blocks, parts, at, by, repo, pr)` | a session's question for someone else, in parts (`pr-watch-ctl.sh question`): its id. Each part plain, each sentence 25 words at most, at least one rule with its link and two choices, else `ValueError` with why; one that blocks waits as an ask does (`questions.py`) |
| `decided(state_dir, key, id, said, at)` | the session says what it read of that question's answer (`pr-watch-ctl.sh decided`), shown as "Decided: …" |
| `blocking_questions(state_dir, key)`, `questions_listed(state_dir, now, site)` | the open questions for others that stop a ticket (its row's "Waits for a decision", My PRs' Ready point 5); every one, newest first, with its two copies, for My tickets |
| `decision_lines(state_dir, key)`, `decisions_print(state_dir, key)`, `decisions_against(state_dir, key, repo, pr, verdicts, at)` | the private review's start lines for the story's decisions, their print kept with the ticket's (a new one marks the review out of date: `bin/selfticket.py`), and each "against" verdict asked of the architect on the story, once per decision; its answer settles that decision (`decisions.py`, `architectask.py`) |
| `work(state_dir, key)` | what it said: `{step, stepAt, question, askedAt}`, and `plan`, its `plan.md` read |
| `move_repo(host, state_dir, acts, key, repo)` | your user named another watched repo for the ticket: its session's start turns `starting` in that repo, why "you named <repo>", the old session's in `from`; its plan, step and question go, its notes stay; then `acts.launch` (`repomove.py`; `pr-watch-ctl.sh repo`, `bin/ticketctl.py`). `ValueError` with why for a repo not watched, the same repo, an open draft PR or no session; `Claimed` for a ticket you claimed |
| `claim(state_dir, key, by, at)` | you are on the ticket: PR Watch starts nothing on it, and its own session on it, or on a subtask of it, stops before its next step (`claims.py`; `pr-watch-ctl.sh claim-ticket`, `bin/tickets/ticketclaim.py`); `(True, {by, at})`, or `(False, the claim kept before)` |
| `unclaim(state_dir, key)` | you let it go (`unclaim-ticket`): the claim that went, or None |
| `extra(state_dir, repo, folder, skill)` | at a start in `repo`: your instructions for it, every repo's then the repo's own, written to `<folder>/instructions.md`, and without the texts for the story's session alone (`"reach": "story"`) to `<folder>/instructions-shared.md` (a file and a text read fresh; all three win over `skill` where they differ, only PR Watch's limits above them); the sentence the first prompt adds, `""` with none. Raises `Gone` for a file, skill or text that is gone: no start (`extraprompt.py`) |
| `rules_lines(state_dir, key, repo)` | a private review's start line (`bin/selfstart.py`) naming the `instructions-shared.md` of PR Watch's session that made the PR: the one on `key`, or on its story building it, started in `repo`; the review reads it and the skills it names first, and never raises what they rule out (a title, a PR state, a layout). `[]` with no such session or file (`rules.py`) |
| `skills(state_dir, repo, folder, skill)` | at a start in `repo`: `skill`, each skill your instructions name for it and the code and test skills those point to (`writing-std`, `code-style-rules`, `verify-changes`), written to `<folder>/skills.md`; the launch adds the file to the session's system prompt, so they are in its context before its first tool call. The file's path, `""` when `skill` is not installed (`skillload.py`) |
| `folder(state_dir, key)` | the ticket's folder, `$WORK` of PR Watch's own session on it; `ValueError` for a key that is no Jira key (`work.py`) |
| `start_record(state_dir, story)` | the story's start as kept: its `state` (`starting` once Start claimed it, `started`, `failed`, `ended`) and the ticket it works on, `key`; `{}` with none (`starts.py`) |
| `send_answer(host, state_dir, acts, key, text)` | Send on a card, for another page that takes your answer (My PRs' Ticket chat): `(status, answer)`; the same mark as the card's, so one answer is sent once (`answer.py`) |
| `builds_by_itself(config, story)` | true while the story builds by itself: Build by itself is on and PR Watch's own session holds the story; each of its PRs then gets a fix session of its own (`bin/fixsession.py`) |
| `fully_automatic(config, story)` | true while PR Watch's own session holds the story and it is Fully automatic: its record's own `full`, else the switch `tickets.auto_full` (`automode.py`); each of its PRs then gets a fix session at once, with Auto-fix and Auto-push on at first sight (`bin/fixsession.py`) |
| `adopt_prs(config, repo, found)` | the PRs of `repo` seen at first sight, `{number: ticket keys}`: each is adopted by its story; the `"<repo>#<PR>"` of those whose story is Fully automatic (`automode.py`) |
| `started(state_dir)` | `{story: its start}` of each whose session runs (`started`), for `bin/ticketgoon.py` |
| `settle_start(state_dir, story, was, value)` | the story's start set to `value` (None: none) while it is still `was`; `False` when it was given up or changed meanwhile (`starts.py`; `bin/ticketstart.py`) |
| `session_of(state_dir, key)` | the start of PR Watch's own session on the ticket, its story's for a subtask, or None: Open terminal's (`starts.py`; `bin/ticketstart.py`) |
| `subtasks_kept(state_dir, story)` | the keys of the story's subtasks, whoever's, as the kept read has them, no Jira read: the Jira keys of PR Watch's session on the story, written again at each check (`read.py`; `bin/sessiongrants.py`) |
| `started_windows(state_dir)` | the starts as kept, a story's and each part's, whose session runs: who holds a window |
| `subtasks_of(host, config, story)` | the keys of the story's subtasks, whoever's, read from Jira now; `[]` with no Jira login: the guard of PR Watch's session on the story lets it push their branches too (`search.py`; `bin/ticketstart.py`) |
| `read_claimed(host, config, state_dir, at)` | Jira read for the try a check claimed at `at`, in a process of its own, unless another reader took it over; the kept read after (`read.py`; `bin/ticketread.py`) |
| `open_dialog(transcript)` | Claude Code's own question dialog open in the session whose transcript is at that path: `{id, questions: [{text, header, choices, multi}]}` of an AskUserQuestion with no result yet, or None (`dialog.py`; `bin/ticketstart.py`) |
| `opened(state_dir, key)` | the session Start in my session opened last on the ticket, `{session, name, tmux, where, repo, skill, at}`, or None: Open terminal's (`mysession.py`, `bin/ticketmine.py`) |
| `checked(key)` | the key, or `ValueError` for one that is no Jira key |
| `taken(host, state_dir, on, key)` | who is on the ticket, as its row says it, or None: PR Watch may start on it (`who.py`). Its branches are the last look's; Start looks again first (`branches.one()`), and Resume leaves out its own session's branch and PR |
| `working_in(state_dir, repo)` | the stories whose session starts or runs in that repo now, in worktrees of PR Watch's clone of it: no tidy-up of the clone meanwhile (`starts.py`; `bin/clonetidy.py`) |
| `Claimed` | what `step` and `ask` raise on a ticket you claimed: `pr-watch-ctl.sh` then says "Stop: …" and exits 3 |
| `Left` | what `before_push` raises on a ticket that left you, with `why`: `pr-watch-ctl.sh` says "Stop: …" and exits 3 |
| `Gone` | what `extra` raises, its words the row's: "your rules file is gone: ~/Notes/coding-rules.md" |
| `Acts` | what the dashboard does for a start, outside the plugin (`start.Acts`) |
| `Facts` | what My tickets' flow asks outside the plugin (`flow.Facts`) |
| `RULES` | the rule of Settings › Tickets' number, `tickets.at_once` (`flow.RULES`): `bin/setup.py` |
| `FOLDER`, `SOURCE`, `TICKETS`, `READ`, `START`, `BUILD`, `ANSWER`, `STOP`, `CHOOSE`, `MINE`, `GROUPS`, `STEPS`, `PUSH`, `PLAN` | its folder in the state folder, its source in the Errors panel, its nine addresses, the steps its own session on a ticket reports, the one before the push, its session's plan in the ticket's folder (`plan.md`: a start then goes on from it) |

## The files it owns

- `<state_dir>/tickets/triage.json`: the one answer per unassigned subtask of an untouched story, `{answers: {SUB: {for, who, after, at, assigned?}}, asking: {STORY: when}}`, written under its lock (`triage.py`)
- `<state_dir>/tickets/states.json` keeps the `session` table under the key of the ticket the session works on (a story's under the story's, a subtask's under its own; a part's under `<STORY>@<repo>`), and Start, Resume, Stop and Build it are its moves by you (`door.click()`).
- `<state_dir>/tickets/states.json` also keeps the tables `question` and `jira` (`flowtables.py`: a session's question, a Jira move reached or asked), log-only like the others.
- `<state_dir>/myprs/states.json`: each PR of yours's state, log-only, `{"pr": {"<repo>#<number>": {state, version, at, ticket, moves}}}`, `moves` its last 20 `{from, to, by, at, why}` (`prkeep.py`, through `core/statemachine.py`); the state map's data.
- Both files of states also keep, in an entry, `reminded` (the `at` of the stay that was reminded) and `remindedAt` (when): `reminders.py` reminds once, at a check, a state that waits for you (Plan ready, Stopped, Asks you, Not yours, Waits for GitHub, Your call, Held, Merge refused) after `tickets.remind_hours` (4); the state map says "reminded 17:05" beside it.
- `<state_dir>/newticket/created.json`: the keys of the tickets the New ticket chat created, `{keys: [...]}`, written under its lock (`newkeys.py`; the chat adds a key, Plan never starts one of them)
- `<state_dir>/instructions/list.json`: your instructions, written whole under its lock: `{items: [{id, where, kind,
  value}]}`; a text's words beside it as `<name>.md`. Each change is a `config changed: your instructions: …` line in
  settings.log.
- `<state_dir>/tickets/<KEY>/instructions.md`: your instructions as the start wrote them; gone at a start with none. `instructions-shared.md` beside it: the same without the texts for the story's session alone; the private reviews read it.
- `<state_dir>/instructions/mine.json`: Start in my session's skill, `{skill}`, `""` for none. A change is a
  `config changed: Start in my session: …` line in settings.log.
- `<state_dir>/tickets/moves.json`: what each Jira move did, `{"KEY:point": {key, point, status, state, said, why,
  at}}`, written whole under its lock (`move.py`); `projectstatuses.json`: the project's status names kept a day,
  `{at, site, projects, names}` (`jiramoves.py`).
- `<state_dir>/tickets/mysessions.json`: the session Start in my session opened last on each ticket, written whole
  under its lock: `{KEY: {session, name, tmux, where, repo, skill, at}}`. Its claim is in `claims.json`, by "Start in
  my session".
- `<state_dir>/tickets/<KEY>/dialog.json`: how many questions of Claude Code's open dialog in its window you clicked,
  `{id, answered}`; a dialog with another id starts again at its first.
- `<state_dir>/tickets/read.json`: the last read, written whole: `{at, site, rows, family, sprints, points, triedAt}`,
  `reading` while a read runs (a later check takes it over after 2 min: its process died), and while the last try
  failed `failedAt`, `error` and `refused` (Jira refused the login). A failed read keeps the rows
  it had; the tab greys them, "Jira did not answer 14:46" in amber by its title. A row: `{key, title, url, status, category, type,
  subtask, priority, parent, points, sprint, blockedBy, components}`, in Jira's rank: your tickets, and those you had
  that are in a testing status now (`testing.jql()`). `family`: the stories of your open subtasks and the subtasks of
  those and of your open tickets, not yours, with `assignee`, whose each one is: a search per 100 tickets, `key in (…)
  OR (parent in (…) AND issuetype in subTaskIssueTypes())`, every page (`search.family()`). The tab lists them;
  `family.py` tells from them what may start; nothing writes to them but the assign of a subtask sorted as yours (`triage.py`). A search that fails keeps the last one, with a
  warning in the Errors panel, and names its tickets in `familyUnread`: one of them with no subtask known starts
  nothing meanwhile.
- `<state_dir>/tickets/statuses.json`: Jira's status names, read once a day from `/rest/api/3/status`:
  `{at, site, names}`; those with "test" or "QA" in their name, and those Settings › Tickets' Testing statuses
  names, are the testing statuses (`testing.py`). A name in Settings that Jira has no status of is left out.
- `<state_dir>/tickets/fields.json`: the ids of the sprint and story points fields, read once a day from
  `/rest/api/3/field` by their schema, never by a name: `{at, site, sprint, points}`.
- `<state_dir>/tickets/<KEY>/`: a ticket PR Watch's own session works on (`work.py`; the session follows
  `skills/pr-implement`). `session.json`, `{step, stepAt, question, askedAt, prSeen, reviewersAsked}`: a new step clears the question. Your
  answer on the card takes the question's place, `asked` (the question), `answer`, `answeredAt` and, while Claude
  Code holds it for your approval, `answerHeld`, until the next step or question. A ticket that left you before the
  push adds `stopped` (why) and `stoppedAt`, until a next step. A move to the repo your user named
  (`repomove.py`) drops the step, question, answer and stop, and `plan.md`.
  `questions.json`, `{questions: [{id, key, role, blocks, by, repo, pr, at, parts, answer: {text, link, at}, read:
  {said, at}}]}`: its questions for others (`questions.py`); POST `/api/tickets/question` `{key, id, text, link}` sends
  their answer, with the link to where it was decided, to the session that asked.
  `decisions.json` (in the story's folder), `{decisions: [{id, text, link, at, question, settles}]}`, and each one's whole text
  in `decision-<id>.md`: the story's decisions, an answered question's or one you added (`decisions.py`; POST
  `/api/tickets/decision` `{key, text, link}`). Its PRs' private reviews read them and keep their print.
  `plan.md`, the session's plan, read by `plan.py`: the lines `Repo:`, `Why this repo:`, `Also needs:`, `Tests not
  run here:`, then one `- [planned|test written|done] <criterion>` with `  Test: <its test>` right under it.
  `notes.md` is the session's alone. A key that is no Jira key names no folder. A ticket you claimed keeps neither a
  step nor a question.
- `<state_dir>/tickets/claims.json`: your claims, written whole: `{KEY: {by, at}}`. `by` is the Claude session that
  ran `claim-ticket`, else the tool `PR_WATCH_BY` names, else "a terminal". The first claim stays.
- `<state_dir>/tickets/starts.json`: PR Watch's own sessions on your tickets, one per story, written whole under its
  lock (`starts.py`): `{STORY: {key, title, repo, why, state, at}}`. A ticket that is no subtask is its own story.
  `state` is `starting` (Start was pressed), `started` (with `session`, `name`, `tmux`, `where`, `kind`, `model`,
  `effort`), `failed` or `ended` (with `error`; `byYou` after Stop on the card). `moved`: the move in words, once its
  session ran. Build it adds `build` (when, kept before the message goes; `builtFor`: the subtask whose plan it was, for
  a story built as itself) and, while Claude Code holds the message for your approval, `held` (its notice). `sprint`:
  the active sprint the ticket was in at its start. `waiting`: the story's other subtasks you pressed Start on while
  this one holds the story; `after`: the subtask this one came after.
  `over`: why its ticket is over ("ABC-11: its PR #201 merged"), kept
  while the next one may not start yet, so GitHub is asked once. `auto`: `plan` when the flow's Plan started it,
  not your Start (your Start on a failed one keeps it, so Plan still waits); `byPlan`: the waiting ones Plan put there,
  which get `auto` when they start. `subtasks`: a
  story built as itself, its subtasks' keys its guard took at the launch; their steps and questions are its session's
  too. `from`: while a start moves the session to the repo your user named, the old session's `{repo, tmux, where,
  session}`, which that start ends.
- `<state_dir>/tickets/branches.json`: the branches on origin that name your tickets' keys, written whole: `{read:
  the Jira read's "at" they answer, keys: {KEY: [{repo, branch}]}}`. Read at the first check after each Jira read
  that worked, from every watched repo, 100 names a call, at most 20 calls a repo. A repo that fails keeps the
  branches it had. A key counts when it stands on its own in a branch's name, in any case.

## How it reads

- The search: `assignee = currentUser() ORDER BY Rank ASC` through
  `/rest/api/3/search/jql` (the old `/search` is retired), page by page with `nextPageToken`: every ticket, cut only
  at 50 pages of 100.
- The sprint field is `com.pyxis.greenhopper.jira:gh-sprint`; the points are `jsw-story-points` (team-managed) or
  the number field named "Story Points" (company-managed). A field not found hides its column.
- A ticket's sprint: an active one, else the next future one; a closed sprint does not count. Each keeps its start
  and its end. Its last closed sprint (`past`) is where a Done ticket shows: a ticket in several counts in its last.
- Plan, Build, Start and the ⋯ menu act only on the tickets not done (`search.not_done()`). A Done ticket in the
  kept read has left you before the push (`left.py`).

## The tab's words

- The groups go by where the work is, top to bottom:
  1. One heading per active sprint, "Sprint 42 · ends Wed 14 Oct · 9", the one that ends first first. Its Done
     tickets in a fold under it, "Done · 33".
  2. "Started, outside this sprint · 2", open: not done, outside an active sprint, and Jira says in progress, or your PR,
     session, claim or WORK.md is on it, or PR Watch's session.
  3. A fold per future sprint, the soonest first: "Sprint 43 · starts Mon 19 Oct · 3".
  4. "Backlog · 4": not done, not started, in no active or future sprint.
  5. A fold per past sprint, the newest first: "Sprint 41 · ended Mon 28 Sept · 23", its Done tickets.
  6. "Done, no sprint · 9".
- A fold stays closed until you open it, and open while the page stays loaded. Without a sprint field: the tickets
  not done in one list, no heading, then "Done · 9". A Done row has no Start and no ⋯ menu, and leaves out PR
  Watch's session on it (its work is over); it still says your PR on it. The branches are looked for only on the
  tickets not done.
- **A story and its subtasks go together** (`family.py`): the story's row, then its subtasks under it, titles
  indented, folded by the caret before the story's title. They show at first in an active sprint (and in the one
  list of a read with no sprint field), folded elsewhere; one you open or fold stays so while the page stays loaded.
  Every ticket of yours shows all its subtasks: yours, then the others, grey, each saying whose it is ("Ana Lopes",
  "Nobody"): PR Watch starts nothing on them and writes nothing to them. Only yours start, one at a time; a ticket
  with no subtasks starts as itself; a story with subtasks, none yours and open, says "No subtask of yours" and starts
  nothing. A story someone else has is grey too and still holds your subtasks, each saying "Story is Ana Lopes's":
  nothing of it starts, but a subtask whose session runs goes on to its PR. A story goes where its row goes;
  it counts as started when any of its rows of yours did. A Done subtask whose story was not read sits under a row
  made from its parent field. The counts count your tickets.
- In a group: tickets that ask you, then running (both from item 2 on), then with a PR, then the rest in Jira's rank.
  A story goes by the first of it and its subtasks.
- A row: key, title (its hover: the parent and the type), status (a dot before it, both coloured by Jira's status
  category, so any team's names work: To Do grey, started blue, a started name with "review" purple and one with "block"
  red, Done green with its title muted; `view.py` `TONES`, `NAMED_TONES`), points, priority with Jira's arrow
  ("⇈ Highest" red, "↑ High" amber, "= Medium" plain, "↓ Low" and "⇊ Lowest" grey, another name as it is, grey;
  `PRIORITIES`), and what happens now: who is on it, the first of these (`who.py` `KINDS`, the words in `view.py`
  `WORDS`). "PR #194 · on My PRs", a link to its card; "Your session is on it"; "You claimed it";
  "Your WORK.md for ABC-123"; "PR #201 by Alex", a link to its card; "Branch ABC-123-void on origin". A subtask's story
  counts too for its claim, its session and its WORK.md ("You claimed ABC-1"); a story's epic is no story. Words are dim
  with a hover, links bright.

## Start and Build it

- **Start takes the story** (`storystart.py`): a subtask's row has no Start or Resume and no ⋯ menu; its story's row
  has them, yours or someone else's. Start on a story calls Start on each of its To Do subtasks of yours, blockers
  first, then Jira's rank: the first that nobody is on starts the story's one session, the others wait for it. A
  session of the story's that ended, or could not start, on a subtask still open gives the story Resume (or Start),
  which goes first. A story with no subtask of yours open, or a ticket that is no story, starts as itself. Start in
  my session on a story says "let's work on <STORY>", in the repo its subtasks point to.
- **Start** shows on a To Do ticket nobody is on. It looks again at the ticket's branches on origin, one call a repo
  (`branches.one()`), then asks `who.py`: anyone on it, no start, and the row says who. Start after a failed start
  checks all again; only Resume, after a session that ended, leaves out the branches and PR that name the key.
- **One session per story, its subtasks in order.** Start on a story's other subtask, while its session runs or its
  draft PR is open, makes the same checks, then the subtask waits: "Waits for ABC-11's PR", dim. After each check,
  once that PR is open (merged or closed too), or the ticket left you, the next one starts: blockers first (a Blocks
  or Depends link), then Jira's rank. It starts in a new session in a worktree of its own, as the guard names one
  ticket; the one before ends first. While that PR is open, the start keeps it (`afterPr`: its number, its branch,
  `linked` when Jira links the two), and the first prompt says the base: that PR's branch when linked, else the one
  the change needs. A waiting
  one that is no longer To Do, yours, or free drops out, with why in Activity. A session that ended before its PR
  holds nothing: Start on another subtask starts it, and the rest still wait.
- **Its PR merged, its session finishes the delivery** (`finish.py`, Settings › Automation › Finish in Jira, on by
  default): each ticket at step `pr` gets an entry in `finish.json`. After each check, when its PR merged, the
  story's session is told once ("PR Watch: ABC-11's PR #199 merged (abc1234). Finish the delivery now by the
  pr-implement skill's \"After the merge\"; then `step ABC-11 done`."); one that had ended on that ticket is started
  again once ("Finish after the merge"), and told when it runs; a session already on the next subtask is told of the
  one before. The skill makes the PR's description true, writes For QA in the story's one status comment, moves the
  ticket and says `step ABC-11 done`. Until then `mergedend.py` keeps the session and `subtasks.py` the next start
  back. Not done two hours after the word: one Errors record, and the session ends as below. A merge older than a day
  (before the switch) is not finished. The row says "Nothing for you now: #199 merged · after-merge waits · <session>" (or "no session"; the ticket then has no card on
  My PRs), then "Nothing for you now: the delivery is done." (`delivery.py`); its own status in Jira is the row's status
  line. Off: nothing of this.
- **A story is done when GitHub and Jira say so** (`finish.py`, `delivered.py`): a ticket that left you or is Done in
  Jira gets an entry too, read back once for its PR (kept as `pr`, never told). A story built as itself whose every
  subtask is Done in Jira and merged or over is `delivered`; the check moves it to `done` in `states.json`, which its
  card, count and session end read.
- **Its PR merged, its session ends** (`mergedend.py`): after each check, a running session at step `pr` whose draft
  PR merged ends once the merge is older than a review pass's stay-open time (`auto_review.stay_open_minutes`,
  default 30). Its window closes, its record is "ended" with "its PR #201 merged", and Activity says "ABC-11: PR
  #201 merged: PR Watch's session on it ended". One with a subtask of yours to come is left to the next subtask,
  above (`subtasks.waits()`): one waiting in line, or one assigned to you since that waits for its sprint or the
  working hours. A story someone else has, or with nothing of yours to come, ends. GitHub is asked once per check
  for a PR's merge: both steps share the read (`prs.Reads`).
- **A second repo** (`parts.py`): a plan's `Also in: <repo>: <change>` (each other watched repo the criteria need)
  starts PR Watch's own session there once the plan is at `planned`: its record `<STORY>@<repo>` in starts.json
  (`starts.kept()` leaves it out; `every()` and `parts()` have it), its worktree `<repo>-<STORY>`, its name
  "plan-<STORY>-<repo>". It takes the story's Fully automatic and Build it; Stop ends it, and a Resume of
  the story starts it again, and one that crashed starts again once per run of the story's session. It ends with the
  story's session, when that session moves to another ticket or into its repo, when the ticket stops before the push,
  or once its own PR merged. With `Merges first: <repo>`, the other PR waits for that one's merge from when it opens
  (`bin/waits/` `after.json`), settled from GitHub at each check. A repo PR Watch
  does not watch stays `Also needs:` with a ticket needed.
- **Before the push** (`step <KEY> pr`), Jira is asked whether the ticket is still yours (`left.py`). Reassigned,
  moved to Done, or out of the active sprint it was in at its start: the session stops there, its branch, worktree
  and plan stay, and the row says "Stopped before the push: reassigned to Ana". Jira down or no login: the kept read
  decides. A subtask that was not yours when its story's session began on it is not reassigned: its story must be yours.
- The repo (`pick.py`): the watched repo with the most PRs and branches of the ticket's parent and its other
  children; then the one the title's leading [tag] names, then the one its Jira component names, case ignored; then
  the repo whose full name (`owner/name`, so in a GitHub link too) the description holds (two: the first in Settings'
  order, and the why says "two repos named"); then
  the one repo whose PR Watch clone at origin's main holds a file the title names (`clonefiles.py`: the clone as it
  is, no fetch); else the only repo watched; else the first, and the session checks it and asks you. Each says why
  ("the title names trading", "trading holds order_service_test.go").
- The session (`bin/ticketstart.py`): a worktree of PR Watch's clone at origin's main,
  `<state_dir>/checkouts/.dev/<repo>-<STORY>`, its window and its name `plan-<STORY>-<repo>` (`build-…` for a start after Build it; bin/sessions/), the skill `pr-implement`, the model of Settings' "Planning a ticket" (at Build it, "Building a ticket"'s: Acts.switch()), and the guard: its worktree
  and the ticket's folder, a branch with the key, no merge, and in Jira only a comment or a move on its ticket, its
  story and the story's subtasks. It runs in Claude Code's auto mode, with
  its skills and PR Watch's command allowed (`bin/devhands.py`'s `ticket_rules()`).
- **The repo your user named** (`repomove.py`): the session asks when the ticket points to another repo. Once your
  user names a watched one, it runs `pr-watch-ctl.sh repo <KEY> <repo>` and stops. PR Watch ends that session and
  removes its worktree when it holds no commit or change of its own. It starts a new one in `<repo>-<STORY>`, its
  first prompt a Resume that says why it moved and to read `notes.md` first. The ticket's folder stays; its plan
  and question go. A repo not watched, the same repo, or a ticket whose PR is open is refused, with why. The
  old session ends only just before the new one launches; a start that fails keeps it, and Start then starts it
  there again (`start.moving()`). Stop, or a start that never finishes, ends the old session too (`end_moved()`).
- **The moves** (`move.follow()`, after each check, also outside the working hours): each point of a ticket's work
  (`movepoints.py`: `start` once its session runs, `pr` once its PR opened, `merge` once a subtask's PR merged, `story`
  once a story's last subtask merged or a ticket with no parent's PR merged) moves the ticket to the status of its row
  in `tickets.jira_moves` (`jiramoves.py`), By itself, or asks on its row (Ask me: `answer()`, Move or Not now). The
  shortest allowed path of Jira transitions to that status by its name (`move.to_status()`, `jirapath.py`), a start
  only from To Do, none out of Jira's done category. What each did is in `<state_dir>/tickets/moves.json`, `{"KEY:point": {key, point, status,
  state, said, why, at}}`: `asked`, `declined`, `done` and `unreachable` are final; a failed Jira call is `failed`,
  goes to the Errors panel and is tried again at the next check. A move Jira has no path for is `unreachable`: the
  row's owner line says, amber, "You: Jira has no way from Pending to Ready to Test."; its hover lists what Jira
  offers ("Jira offers Closed, Won't Do from Pending."), the second line of the kept words. A start whose record keeps `moved` (before Jira
  moves) moved already. Nothing moves under a story that is not yours. A merge (`merge` or `story`) whose story's
  status comment says in its For QA part "Can QA test it: No" goes to Closed by itself, whatever its row says, and
  the row says "Closed: QA cannot test it" (`qacall.py`); a failed read of the comments is a failed move.
- **Build it** shows on a plan that is ready (`planned`). It tells the session. A message that did not reach the
  session says why on the row. One Claude Code holds for your approval: the row says "You: approve Build it in its
  session." A second press while the first tells is refused.
- The row (`own.py`): its owner line is `card.SAY`'s (see The card), the step it is at in its hover; Build it on a ready
  plan; "PR #201 is open, on My PRs." is a link to its card.
  One that could not start says why, with Start; one whose session ended, with Resume (`sweep()` finds it as the tab
  draws); "You: you stopped it. Resume goes on from its plan.", with Resume, after Stop. A Resume keeps its repo, and
  says in the first prompt whether Build it was said. "You: approve what waits in its session.", amber, while a prompt
  in its window waits for you: auto mode falls back to asking after 3 blocks in a row or 20 in all. Its card has Open
  terminal.

## My tickets' flow

Config.json's block `tickets`, each switch off by default. Each step runs after each check of the watcher, inside the
working hours only (automatic work), with a Jira login: Build, Ask for reviewers, then Plan, each on its own (one that breaks goes
to the Errors panel, and the others still run).
The switches are the stepper at the top of the tab (`dashboard/ui/mineflow/`, the tab's answer's `"flow"`:
`flow.switches()`); the page turns one as My PRs' are turned (`pr-watch-ctl.sh ticket-plan-on`, …: `prwatch.py
set-ticket-plan`, `bin/settings/switches.py`), into config.json and settings.log. Sessions at once is in Settings
› Tickets, and Ask for reviewers are in Settings › Automation; their rules are `RULES` (`flow.RULES`, in `bin/setup.py`'s), checked as you type and by Save.

- **Plan** (`auto_plan`, `autoplan.py`): PR Watch starts its session by itself, as Start does, on each story, and
  each ticket of its own, with a To Do ticket of your active sprints that nobody is on and that no open "is blocked
  by" link holds (a story's subtasks blocking each other go in order). It starts the story, never its subtasks one by
  one. It goes in the order of the tab's rows: the sprint that ends first first, then Jira's rank. It never plans a
  future sprint or the backlog.
- **Sessions at once** (`at_once`, 1 to 4, default 1): Plan starts one only while fewer of PR Watch's sessions on your
  tickets plan or build, one per story. A session counts from its start until its draft PR, also while it asks you or
  waits for Build it; one stopped before the push does not. Start you press runs at once, and counts. The others wait:
  "Queued · 1st", "Queued · 2nd", dim, with no Start.
- What Plan leaves to you: a ticket PR Watch's session worked on before (its folder: it ended, could not start, or you
  stopped it), yours to Resume; a story whose session ended on a subtask still yours (Resume it first). A story PR
  Watch's session holds takes its new subtasks into its line ("Waits for ABC-11's PR") and no session. A Jira read that
  failed starts nothing: its rows may be old.
- A session Plan started that could not start holds Plan: the same cause would fail the next ones too. The queued
  rows say so on hover. Plan tries that ticket again at the next check, or at once when you press Start on it, and goes
  on once it starts, leaves your open tickets, or someone else is on it.
- **Fully automatic** (`auto_full`, `automode.py`): every ticket's default for Auto-fix and Auto-push on its PRs. A story
  record's own `full` (a bool: Start's dialog when its pick is unlike the switch, or the card's Flow switch) wins; a
  record with none follows the switch, and a flip of the switch reaches only those (`saved`).
- **Build** (`auto_build`, `autobuild.py`): a plan that waits for Build it is built as if you had pressed it, whatever
  its points. The session is told, as by Build it. A ticket you claimed waits for your Build it. One its session did not get goes
  to the Errors panel, and the next check tries again. A plan Build takes has no Build it on its row, and says
  "Builds by itself · waiting since 20:31" (`buildwait.py`). After 10 minutes inside the working hours (from the
  first check inside them that saw it wait, the start's `waitFrom`) it turns amber, "waiting 12 min, longer than
  usual", and one Errors record per ticket says why; it goes when the build starts. A check outside the hours drops
  the count.
- **Ask for reviewers** (`ask_reviewers`, `reviewers.py`, Settings › Automation, on by default): the session's PR opens
  ready for review, so GitHub has asked its code owners by the check after it is first seen (the ticket's `session.json` keeps
  `prSeen`). Then it asks one recent reviewer of the repo when GitHub requested nobody (`bin/reviewask/`): once, the
  ticket's `session.json` keeps `reviewersAsked`, so it holds after the story's session moved on to its next subtask. Never on a ticket you claimed or whose session you stopped. A draft of the session's is
  marked ready (`gh pr ready`) at the check, whatever this switch says, and asked at a later one. One GitHub refuses goes to the Errors panel, and the next check tries again.
- The session's first prompt says the Plan switch started it; its message for Build says the switch said yes. Each
  start and build is one line in actions.log ("Plan by itself", "Build by itself").

## The card

A click on any row but its key (Enter or Space too) opens its one card under the row; a second click folds it. The key
opens the ticket in Jira. The row is the top of the card, one rounded surface (`dashboard/ui/mytickets/`,
`dashboard/ui/ticketcard/`). The card says no sentence of its own: the row's owner line does. The one place the owner
line is written is `card.SAY`, by `situation.py`'s name, the row (`own.py`) and the card and My PRs' story groups all
read it: a label, "You:" while it waits for you or "Nothing for you now:", and the words (`card.line()`):

| situation | owner line |
|---|---|
| starting | Nothing for you now: PR Watch starts its session in api. |
| failed | You: it could not start (why). Start tries again. |
| ended | You: its session ended (why). Resume goes on from its plan. ("you stopped it." after Stop) |
| left | You: it stopped before the push (why). Its branch, worktree and plan stay. |
| dialog | You: pick an answer in its window. |
| asks | You: answer its question before it plans the build. ("before the build", "while it builds"; "answer its 2 questions.") |
| answer held, build held, prompt | You: approve your answer, Build it, what waits in its session. |
| plan ready | You: its plan is ready, 4 criteria. Build it starts the build. (Build by itself on: "Nothing for you now: … PR Watch builds it.") |
| answered, planning, building | Nothing for you now: it has your answer and goes on. / it reads the ticket and writes the plan. / it builds the change, 1 of 3 criteria. |
| pr | Nothing for you now: PR #201 is open, on My PRs. |
| blocked | You: ask the architect: copy the question from Questions for others, at the top of My tickets. |
| finishing | Nothing for you now: #199 merged · after-merge waits · <session> |
| done | Nothing for you now: the delivery is done. |
| Ask me move (`move.py`) | You: its last subtask merged. Move it to Ready to Test? |

`own.WORDS` keeps only the row's kind, its hover (title) or link (href) and its button; the step it is at ("Building ·
tests, 3 of 4 criteria", "ABC-12 · Plan") is in the hover. A story's subtasks are a part of the card, "Subtasks · N"
(`dashboard/ui/ticketsubs/`), never rows under the story. The parts, each a small muted heading over full-width
content:

- **Subtasks · N** (a story): a head line, then a line each with its status and who acts; a click opens its detail
  in place.
- **Flow**: the Fully automatic switch with a "?" (`c.prs`).
- **Question**: the question, the answer box and Send. Send tells the session your answer with its question through
  the messenger (`answer.py`), from the Mac or the phone; then "Your answer: …" stands in its place until the
  session's next step. Its message carries the answer's mark: a send that timed out is tried again, then typed
  into the session's window, and the same answer pressed again is not sent again once the session's log holds it.
  One the session did not get keeps the question, your words stay in its box (after a reload too), and the row says
  why; a session that is gone says to press Resume. A question that names a draft (a `jira-comment-*.md`, or any `.md` in the
  ticket's folder) names it by its file name, and its text folds under it with Copy (`drafts.py`, `GET
  /api/tickets/draft`, only inside that ticket's folder; `dashboard/ui/draftfold/`). One Claude Code holds
  for your approval: the row says "You: approve your answer in its session.", amber, and Errors says where. A step clears
  only a question its own run asked: one asked before the session started again stays, with its box.
- A story built as itself: its session works its subtasks one after another and reports each step and question under
  the subtask's key (`storywork.py`). The story's row hover says the newest step among them ("ABC-12 · Plan"); with a
  question open on any of them, "You: answer its 2 questions.", amber, and the card shows each question under its
  key with its box. Its answer goes to the story's session. The start keeps the subtasks' keys its guard took (`subtasks` in
  `starts.json`).
- **In its window**: Claude Code's own question dialog (AskUserQuestion) open in the session's window, read from its
  transcript (a tool_use with no tool_result yet, `dialog.py`): its question, each choice a button. A click presses
  the keys that pick it in the window, Down to the choice and Enter, as a person would (`dialogpick.py`); the row says
  "You: pick an answer in its window.", amber, meanwhile. A dialog of several questions takes a click each, then one more Enter submits
  them. A question of several choices has no buttons: answer it in the window.
- **Steps**: Read, Plan, Build, Test, PR; done green with ✓, the current one amber when it waits for you and
  blue while it runs. "Tests not run here: …" after them when the plan says so.
- **Repo**: the repo and why, the plan's when it wrote them; "Also needs: …" for a second repo.
- **Acceptance**: each criterion of `plan.md`, with "· test written" or "· done"; "No plan yet." before it.
- The buttons: Open terminal while its session runs, on the Mac only (the page's terminal on its window,
  `dashboard/termsession.py`); Stop while it starts or runs. Stop ends the session and keeps its
  branch, worktree and plan (`stop.py`); the row then has Resume.
  A running ticket's card is on My PRs, where Open terminal and Stop are too; Build it is on the plan's
  message in its chat, on a phone too.
