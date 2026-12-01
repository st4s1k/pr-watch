---
name: background-claude-jobs-are-jobs-not-runners-one
date: 2026-11-07
section: how-we-build
state: in force
---

# Background Claude jobs are jobs, not runners. One Jobs table shows when each runs, on its own conditions, and each has its own model, effort and source (2026-11-07).

The groom, the docs sweep, the doctors and the errors triage have no lane and
no items. The devboard shows them in a Jobs table under Runners, in the same look. Each row has the job's state, its
last run, its next run ("on trouble" for the doctors), its share of the week and its Session. The groom and the docs
sweep also have Run now. The Settings table has a row for each job, with one model, one effort and a source. Each
starts at what it used before. The watchdog starts the docs sweep once a day in a tmux session of its own, as it
starts the groom's sweep. Waiting on the side keeps only what waits on the maintainer.
Was: the four borrowed the Features runner's settings, its plan line for three and its build line for the docs sweep.
The docs sweep ran inside the Features runner's loop. So it waited while that runner built, and never ran while it was
stopped. The doctors showed as a bare "1 of 3".
Why, from three quizzes on 2026-11-07, 03:09 to 03:17. The maintainer asked when the groom runs and how to start it by
hand. They also asked to set its model and effort, and what the doctors are. A sixth runner would add a "not a lane"
case to about 8 devboard files that count five runners. A runner's Start, load hold and build steps give a job
nothing. The known pattern is a scheduled job with a Run now button, as in GitHub Actions. Tools item jobs-table.
Then (2026-11-07, 14:16). Each row says when its job runs, and a cron line in Settings sets it. The table also gets
the release cut, the tests job's night run and the Windows and Linux check. Next run shows the local time, the line in
words and any event rule, such as "after each release". The Groom row's times are its model sweep, with what the last
sweep did. Its hourly code check moves to the hover. The doctors and the errors triage start on trouble and show that
rule as text, and their off stays the Pause. Each job's row in Settings gets a When field with the line and its words
under it. The three timers' rows hold only that field. A wrong line is refused as you type, and an empty line means
Off. A job is due at the first watchdog look after a cron time. So a time missed while the Mac sleeps runs at the next
look, as anacron does. Its own rule still says whether there is work, such as a DECISIONS change for the groom's
sweep. The defaults keep today's times. The croner crate reads the line and writes its words, with jiff. The docs
sweep reads the changed pages daily and every page weekly.
Was: the heading said "One Jobs table shows them, and each has its own model, effort and source". Three jobs ran 24 h
after their last start, so their time of day drifted. The Groom row showed its code check's times, and only a command
turned its sweep off. This entry said the docs sweep ran once a day and left out the weekly read.
Why: on 2026-11-07 the maintainer asked that each job say when it runs and that it can be set. In their quiz they
picked a cron line with its words over three fixed choices. They also picked croner over cron and saffron, and the
three timers in the same item. Tools item job-when.
Then (2026-11-07, 15:26). The jobs get a Jobs card of their own under the Runners card, with their table and a
Settings part of their own. The runners' Settings card keeps the five runners and By size. Each job's row starts with
Pause or Resume, then Session, as a runner's row does. A control that cannot act on a row stays in place, greyed, with
its reason in the hover. Run now is a flat icon of its own after Next run. It is not Play, because Play is Resume. No
bordered button with words sits inside a table. A job's Pause holds its next start and lets a running session finish.
That is the dev chat's pick, and Airflow's pause works the same way. The tests job keeps its one Pause.
Was: the Jobs table sat at the foot of the Runners card. The job rows sat in the runners' Settings card under Plan.
Run now was a bordered button with words. Only the triage had a Pause.
Why: the maintainer, from 14:45 to 15:13, "this button style has no place inside a table", "I want to be able to pause
any job I want", "put the pause before the session button", "I think we need a jobs section ... with a separate
settings section, not mix em all together in one settings section", "no pause button, no session button". Then "yes"
at 15:26 to the redrawn mock. Tools item "the Settings card lines up, and the jobs get a card of their own".
Then (2026-11-10 02:25). The groom gets a freer prompt first, then runs on Fable 5.2. A dig settles which queue moves
it may make itself. Why: in 3 weeks it made 28 moves against 388 by hand, as its prompt forbids most moves. A better
model is wasted while it may not act. The maintainer picked this order at 02:24.
Then (2026-11-12). The Pause on every job is built. Its hold ids in `state/holds.json` are `groom`, `docsweep`,
`doctor` and `errors` (the errors triage). `prw-dev run pause <id>` and `resume <id>` write them. Under the top Pause,
a Resume of one runner or job ends the top Pause. Every other runner and job is then paused on its own. The tests job
(`suite`) stays out of that rule, as before. The triage session's `flags()` keeps `pauses` empty. With `errors` named
there, its Pause would end a triage that runs, and a job's running session must finish. While Doctors is paused, a
runner that stopped with a word stays down until Resume.
Was: only the top Pause held the jobs.
Why: the maintainer on 2026-11-07, "I want to be able to pause any job I want". Tools item jobs-card.
Then (2026-11-13). The devboard's group "Waiting on the side" is gone, and so are `dev/inbox/` and `inbox-take`. An
inbox file never waited on the maintainer. The runner took it in at its next pass. "Needs your answer" stays in
/progress only. Why: the maintainer on 2026-11-11, "your picks btw". The picks were to remove the group and its inbox
count, with no "Needs your answer" in its place. Tools item inbox-goes.
Then (2026-11-14). A runner's and a job's "Share of the week" is called "Share of use". It is each one's part of what
the week used, and the parts add up to 100 %. It was a runner's units over 1 % of the week with the resets added back,
so five runners read 131 % while This week said 49.7 %. Why, the maintainer, 2026-11-14 04:08, "2. yes". Tools item
`share-of-use`.
Then (2026-11-15 15:03). No cron lines. Every job runs on its own conditions, and Next run says them in words, as
Doctors and Errors triage do. The When column, the Timer table and the croner crate go. Each job's rule lives in its
own entry. Was: the heading said "each has its own cron line, model, effort and source". Why: no When box was ever
changed, and a box showed a gate as the schedule. Groom said "At 12:15" and ran 19 times at other hours on
2026-11-14. The maintainer, 2026-11-15 01:06, "these crons are confusing", then "your picks" at 15:03. Topic
cron-settings.
Then (2026-12-01): a dig is a job too, with its own Jobs row, started by the watchdog. The Tools runner no longer runs digs between items. See DECISIONS "The devboard needs no chat".
