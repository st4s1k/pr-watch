---
name: each-runner-picks-one-source-subscription-api
date: 2026-10-25
section: how-we-build
state: in force
---

# Each runner and job runs on Order or one source, and every source has its own switch (2026-10-25, updated 2026-12-16).

On the dev board's SETTINGS card the switch is the first line in each runner's
box, above plan and build. It sits there since it covers all that runner's sessions. A runner uses the API key only
while its own switch is on. The credit is one pool. The card's foot says only "$X spent · Billing ↗", and when it is
used up every runner's switch goes off. Cloud stays a switch per runner, off. Why: the maintainer, "should we move api
credit into each runner, or move cloud out of each runner to common settings?", picked "API credit into each runner",
then "Queue as drawn" on ~/.pr-watch-dev/mockups/settings-api-credit/after-80.txt.
Was: Each runner has its own API credit switch; the credit's spend is one line for all (2026-10-25).
Then (2026-10-25) each runner picks one source, subscription, API credit or cloud, as a radio group (the cloud switch
per runner goes into it). The foot holds a master switch for API credit and one for cloud. Off means no runner uses
that source. Each keeps its pick (shown dim) and runs on the subscription meanwhile. Why: the maintainer, "both global
and granular control over usage sources", picked "Global is a master gate" and "Separate switches", "make sure it
works like a radio button", then "lgtm" on ~/.pr-watch-dev/mockups/settings-api-credit/settings-api-credit.png. And its narrow
layout keeps the boxes. Under BOX columns each runner stays in its box, model and effort on two lines, lines wrap
inside, never cut. Why: the maintainer, "narrow layout is bad", then "lgtm" on narrow.png there.
Then (2026-10-25): the 2026-10-22 "API credit used up" line in queue.log was false. The sessions got "Credit balance
is too low" because the credit was not granted yet. When it really runs
out, the runners fall back to the subscription by themselves. Never state a balance that was not read this turn (the
maintainer, after a wrong amount left, with the Console showing less: "never assume the credit total balance if
you don't know").
Then (2026-10-30): a fourth source, Antigravity, the maintainer's Google AI plan, and every runner picks it. The
runner starts `agy -p` (Antigravity's command line, already signed in on this Mac, run like `claude -p`) with the same
model the session would get. That is Claude Sonnet 5.5 or Opus 5.5 at its effort. It runs with no approval prompts, in
the item's worktree. When Google's quota refuses a session, it goes on at once on the subscription. The runner tries
Antigravity again after the refill (the time the refusal names, else 5 h). A master switch sits beside the other two.
Antigravity's sessions never count against the Claude week. The subscription is kept for what needs Claude Code. That
is the maintainer's own work (PR Watch's reviews, their tickets), their own sessions and the dev chat. A newly granted API
credit is spent first, since it expires. The dev chat's helpers move to Antigravity as T3 Code threads, each in its
own worktree. This happens once T3's default permissions are Full access (auto mode refuses to set it). No allow rule
for `agy` (the maintainer: "why do you need direct access to agy if you have t3 chat"). The runners start `agy`
themselves: they run at night and never wait on a window being open. Antigravity never blocks work (the maintainer:
"make sure antigravity usage doesn't block work, if exhausted, switch"). A runner's session that is refused, ends with
no result or goes silent goes on at once as a Claude session. A helper's T3 thread that does the same is switched at
once to Claude in the same thread, its context kept. Antigravity is tried again after the refill. Built in the
TypeScript runner, although tools are Rust now, because it is small, needed now, and carried over in the tools' move
to Rust. Why: the maintainer, 2026-10-30: "analyze on max how to best delegate and spend usage between existing
subscriptions", "I don't want any approvals blocking work", "I also don't want to participate in the process of
connection", then quiz: "Queue it, all runners", "I'll add the rule", and T3 "Keep it". That week, the runners took 30
% of the Claude week, the dev chat about 20 %, PR Watch 13.5 %. Antigravity offers Claude Sonnet 5.5 and Opus 5.5
beside Gemini, each family with its own 5-hour refill and weekly cap, numbers unpublished.
Then (2026-10-30, 23:20): Cloud leaves the sources. Cloud credit cannot be bought. The one-time launch credit ran out
on 2026-10-17, and cloud sessions now spend the same Claude week as the subscription. Paid extra usage is billed at
API prices for local sessions too, which API credit already covers. Source offers Subscription, API credit and
Antigravity; the cloud switch and the runner's cloud path go (tools item drop-cloud-source). The same evening every
runner's source became Antigravity and its switch went on. Why: the maintainer, "is cloud a viable source? ... can it
be purchased I mean, if not, I don't think we need that choice anymore", then quiz: "Drop it" and "On for all five
now".
Then (2026-10-31): on Antigravity, grooms and the docs sweep run on Gemini 3.8 Flash; plans and builds keep Claude.
The two families have separate pools (that night 23 % of the Claude week left, 89 % of Gemini's), and a refusal holds
only its own family. Why: the maintainer, "have you weighed the agy model usage rates relative to their capability, or
are you using claude models in agy cause its consistent?" (it was consistency, not weighed), quiz "Grooms and docs on
Gemini Flash" (tools item agy-light-sessions-gemini).
Then (2026-11-01): every session runs on Claude again, grooms and the docs sweep too; no Gemini model is used. Gemini
3.8 Flash on high scores 31 on Artificial Analysis' index, as Sonnet 5.5 on medium (30). That is against Sonnet high's
41, at $7.77 a task against $1.64; its read-only queue check named two items shipped that were not. Why: the
maintainer, "keep all claude".
Then (2026-11-03): every build and fix runs on Antigravity's Gemini 4 Argon high first; plans, grooms, reviews and the
docs sweep stay on Claude. When Argon's week is out or a run stops partway, the session goes on as Claude at once, as
today. Why: Argon's week was 100 % left and Antigravity's Claude week 1 %. Argon trails Claude by 3 to 8 points on
coding boards, far above Flash (dev/topics/antigravity-argon.md). The maintainer: "nah, I want some coding tasks
building, why not?", then "every build on Argon first" (tools item builds-on-argon).
Then (2026-11-06): with both switches on, a session goes down one order. The order is API credit, Antigravity's Claude
models, Antigravity's Argon (builds and fixes only; plans stay off it), the subscription. A used-up source is skipped,
never switched off. API credit's switch stays on when the credit runs out, and pressing Antigravity's switch no longer
wipes its wait. A source comes back as soon as it can. Antigravity returns at its refill time, read from its quota.
API credit returns an hour after its refusal, by the next session trying it (a refused call costs no tokens, so no
probe). The runner's Source dropdown stays, so a runner can still be held to one source. "Argon" means the strongest
Gemini for coding Antigravity offers, not a fixed name. Why: the maintainer, "I want to be able to switch both of
those, to keep them on, but the fallback still would work", "as soon as available use those", "API > Antigravity
(Claude) > Antigravity (Argon - or latest strongest for coding) > Subscription", quiz "It stays", "if it can be code
only, no token usage, then hourly is ok", "Keep plan off Argon" (tools item source-order).
Then (2026-11-06, 13:36): the order is set in Settings, not in code. A small Sources table under By size holds a Plan
order and a Build order, shared by all runners. Each step is a source. Antigravity steps also name a model, picked
from the models agy lists live, so a new Google model shows up by itself. API and subscription steps use the runner's
own Plan or Build model and By size effort. Steps can be added, removed and moved. A runner's Source dropdown says
"Order" or holds it to one source. The defaults are today's. Plan is API, Antigravity Claude, subscription; Build adds
Antigravity Argon before the subscription. Why: the maintainer, "I want to be able to configure in settings what I
want for plan and for build, what kind of approach, not hardcode (no argon for planning) what if google releases a
cool coding model", quiz "One per stage" and "Runner's model".
Then (2026-11-08, 01:32). The docs sweep and the errors triage run on Gemini 3.8 Flash through Antigravity again,
reversing "keep all claude" (2026-11-01). Saves up to 3 % of a week. Risk: Flash once called two unshipped items
shipped. The maintainer picked it (topic week-split).
Then (2026-11-08, 02:14). The API credit and Antigravity switches get one place, for runners and jobs alike. It is a
Sources card in the left column under Runners and Jobs. It holds both switches with their used-up and quota lines,
which leave the Runners card's foot, and the Plan and Build orders. Every runner and job has "Order" in its Source
dropdown, and it is the default, stored as no key. A row can still be held to one source. A job follows the order of
its stage, Plan for groom, doctor and triage and Build for the docs sweep. A job held to Antigravity on Gemini Flash
falls back to its Claude model when Flash is used up. That is Sonnet for the docs sweep and Opus for the triage. It
does not wait. Why: the maintainer, "I still don't like that we configure API and antigravity in runners, either
duplicate them , or find a common place for them cause it affects jobs as well as runners", then a yes to the mockup,
B with B1 (topic sources-place, tools item source-order).
Then (2026-11-21, 03:58). Each source keeps a list of models it never runs. Antigravity starts with Gemini 4 Argon and
Gemini 4 Hydrogen excluded. A second table in the Sources card says which model and effort on one source equals which on
another, and a fallback takes the equal one. The agy call passes any effort agy lists, so Neon xhigh reaches agy. The
seed rows come from the Artificial Analysis Intelligence Index: Sonnet up to high is Neon low, Sonnet xhigh and max and
Opus medium and high are Neon medium, Opus xhigh and max are Neon high, Fable high is Neon xhigh. "Argon" above now
means the build step's Gemini model, today Neon. Why: Argon scored 50 at about $10 a task against Neon medium's 55 at
$1.90, and Hydrogen scored below Neon at each cost. The maintainer, "we need to update devboard to exclude specific
model from source like argon, and we need another table in sources that maps capabilities from one source model and
effort to another source model and effort", then "yes" (topic neon-builds, tools item
item-excluded-models-each-source-keeps).
Then (2026-11-21, 04:07). The usage gate judges a lane by the pool of the step it would run on, so a lane on Neon is not
held for the Claude week. When the gate has no room in the Claude week, the subscription step waits. The session starts
again on the first Antigravity model whose quota refills. Why: to crawl through the weekend on Neon and keep the Claude
week. The maintainer asked "will the devboard be able to resume work when neon is available again? crawling through the
weekend on neon", then "I'd do it with an agent to make sure it's done promptly and ensure continuous work" (topic
neon-builds).

Then (2026-11-22): Sonnet medium and high equal Neon medium, not Neon low. Sonnet low stays Neon low. Why: Artificial Analysis shows Sonnet 5.5 Max at 55, the same as Neon medium. It shows no score for Sonnet below Max or for Neon low, so the low row was a guess. The maintainer: "yes". The seed rows in dev/board-window/src/reader/sources.rs still say Neon low; state/sources.json holds the change.

Then (2026-11-22): Gemini 4 Argon is a third Antigravity pool with its own weekly limit and its own refusal wait
(`state/antigravity-argon-until`). A session judges an Argon step by Argon's own week, never by the Gemini or Claude
week. Argon leaves the excluded list, so only Hydrogen stays excluded. It is the last Antigravity row of the Build
order, after Neon and before the subscription. Plan stays off Argon. Why: Argon's week sat at 100 % while the Claude
week was spent and the Gemini week was at 9 %, and every lane stopped (2026-11-22 06:43). The maintainer: "yes" (topic
argon-pool, tools item item-gemini-4-argon-is-a).

Then (2026-11-22): The usage gate asks only when the first source of the step's order that can run now is the subscription. A
runner walks the Plan order for plan and review, the Build order for the rest, skips what cannot run now (a pool under its floor
or resting, the credit off or used up, an excluded model) and starts at once on the first source that can, the API credit or an
Antigravity pool, whatever the Claude week says. A wait is looked at again at each look, so a source that opens ends it. A session
that stops partway goes on by the same walk from the top of its chain, with the same goes-on words, and takes the subscription
only with room in the Claude week; with none left it waits and goes on at the first source that opens. Why: from 06:43 to 16:05
the Features runner waited for the Claude week at 100 % while Argon and later the API credit could run. The maintainer: "I don't
want everything to stop when claude usage is consumed, there should be auto check if agy is available to use it", and "if
something fails mid session".

Then (2026-11-22): The subscription is no longer always last. A source order may put steps after it, and the session walks the

Then (2026-12-01): Only a full Claude week sends a session to an API credit placed after the subscription, never a wait of the usage gate. With a gate wait the session waits for room or a pool. A credit placed before the subscription runs as before, whether the subscription is excluded or not. Why: on 2026-11-23 six sessions took the credit with the week near 10 %.
order as written: Antigravity Claude, Neon, Argon, the subscription, then the API credit. The subscription runs when the usage gate gives room in
the Claude week; with no room the session goes on to the API credit at once and says so in queue.log. Only when nothing after
the subscription can run does it wait for a source, as before. An order with no subscription step still ends on one, and Add
step puts a new step last. Why: the API credit is the last resort, after the Claude week. The maintainer: "agy > subscription >
api credits".

Then (2026-11-24, 21:27): Antigravity runs on a paid Gemini API key, never on the Google AI sign-in. Google bars a task queue or an agent that drives `agy` on a consumer sign-in (a Google collaborator, issue 1493 of google-antigravity/antigravity-cli, 2026-11-12), and our runners were that. The key is in the keychain as `prw-gemini-api-key`. A session reads it once when it starts and gives it to `agy` in that process only, with `--settings` set to the Gemini provider, so the maintainer's own `agy` stays on the sign-in. The key is never in a log, a file or an argument, and a line of agy's stderr that holds it is cut to `***`. A source with no key is off: the session drops its step and queue.log says so. Only Gemini models are offered. The Claude models, GPT-OSS and the Orchestrator models are not, and an old file's step on one is skipped as unlisted. The Plan order has no Antigravity step. The Build order has one, Neon, at the effort the equal levels give. Argon leaves it, since a key bills every token and Argon ran about $10 a task against Neon's $1.90. Company data goes to Claude: a prompt that names a company ticket, repo, org or host from the config (`session/company.rs`) never starts on Antigravity, and a config that cannot be read counts as company. This ends the Then of 2026-10-30 on Claude Sonnet 5.5 and Opus 5.5 in Antigravity, with its line on the dev chat's helpers as T3 Code threads. It ends the Thens of 2026-11-06 and 2026-11-22 on Antigravity's Claude and Argon pools as far as they name those pools. Tested by hand on 2026-11-24: plain Neon took 75 s for about $0.26 and was right. Neon leading three Hydrogen workers took 156 s for about $0.30 to $0.65 and was right too. The swarm stays out. Why: the maintainer turned Antigravity off on 2026-11-24 at 20:24, made a key in AI Studio and prepaid $20, then said "ok" at 21:27 to plain Neon on the key (topic agy-terms, [agy-terms-8]).

Then (2026-11-25, 17:35): The dev chat's helpers stay on Claude and do not move to T3 Code threads on Antigravity. Google also bars an agent that drives T3 Code on a consumer sign-in, and the Antigravity source now runs on the maintainer's paid Gemini key. This ends the T3 line of 2026-10-30. The maintainer: "we decided to use my api key for gemini, so no need for t3".

Then (2026-11-25, 22:30): While Antigravity is off nothing starts `agy`, so no session, model list or quota read does. The model list signs in with the key by the `authenticate` request, and a refused sign-in asks for no session. A run whose agy log says `authMethod=consumer` turns Antigravity off and tells the dev chat. Why: two sessions ran on the Google sign-in on 2026-11-25, at 22:12 in the errors runner and at 22:25 in the tools runner. Both runners still ran the code from before the key. A runner starts a session in its own process and takes new code only between two items, and the errors runner never takes it. The tools runner had run since 10:16. Old code reads `state/antigravity.on` too, so the switch of 18:08 started `agy` there with no key and no `--settings`. The keychain did not fail.

Then (2026-11-26): A refusal rests the Gemini key an hour, or until the time it names. It was 5 hours, the refill of Google's plan. Billing is told before a rate limit. Billing is an `error_code` of 402, `prepay` or `FAILED_PRECONDITION`. A rate limit is an `error_code` of 429 or `RESOURCE_EXHAUSTED`. The reason is kept in `state/antigravity-key-why`. A saved order drops the steps a key cannot run. Why: the first real refusal on the key was billing (2026-11-26 03:21), and it said `RESOURCE_EXHAUSTED` too. The Build order saved on 2026-11-25 held only steps a key cannot run.

Then (2026-11-26, 11:20): Antigravity stays off, and the Gemini key gets no more money. The prepay paid for 9 Neon sessions, about 2 items, before Error 402 at 03:21. One item takes 3 to 5 sessions, and Google bills thinking as output ($15 per 1 M on Neon). The Claude subscription does the builds, and a full week waits. The key code stays, so a future yes only needs `prw-dev run antigravity on` and credit. Why: the maintainer, 2026-11-26, "that's not cheap, I thought $20 for 10+ items would be great", then "Keep it off" (topic agy-terms, [agy-terms-10]).

Then (2026-12-04, 13:10): Antigravity runs on the maintainer's Google AI sign-in again. It offers its Claude models (Sonnet 5.5 and Opus 5.5) as well as Gemini. Google rewrote Section 6 of the Antigravity terms. A harness may now call the unmodified `agy` as a tool or subagent and run its CLI headless. It still bars reuse of agy's OAuth tokens, a raw model proxy and pooled accounts, and a breach suspends only Antigravity, never the Google account. Our runners start the unmodified `agy` for a whole task, so they are the allowed case. The sign-in is the default; the Gemini key stays as a second way that a setting picks. The `authMethod=consumer` stop goes. Company data still goes only to Claude. This ends the Thens of 2026-11-24 and 2026-11-26 (11:20) as far as they bar the sign-in or keep Antigravity off. Why: the maintainer, 2026-12-04, "do it now so that we can start saving claude usage" (topic watch-followups, [agy-terms-11]).

Then (2026-12-04, 16:00): the Plan and Build orders show Antigravity as four sources next to Subscription and API credit, six sources in all. Antigravity has a subscription way, the Google sign-in, and an API way, the Gemini key, for each of its two pools. A step names its source, and each source has its own rest. This replaces the one setting of 13:10 that picked the way for all steps. Why: the maintainer, 2026-12-04, "here should be clearly visible if it is subscription agy or api key, just like claude".
On the subscription, the Claude models and the Gemini models each draw on a pool of their own. So the subscription rests per pool. A refusal on a Claude model rests only the Claude pool, and Gemini steps go on, and the reverse. The key sources rest each on their own too, one for the Claude pool and one for the Gemini pool. Why: the maintainer, 2026-12-04, "antigravity has 2 usage pools, one for claude and other for gemini".
So Antigravity is four sources, each with its own rest and model list. In order they are Antigravity Claude subscription, Antigravity Gemini subscription, Antigravity Claude API and Antigravity Gemini API. The subscriptions come first. A source with no key drops its steps and says so. Why: the maintainer, 2026-12-04, gave the four names and "in this order, subscription is prioritized".
The default Plan and Build order is Antigravity Claude subscription, Antigravity Gemini subscription, Subscription, API credit, then the two Antigravity API sources last. Why: the maintainer, 2026-12-04, said the API is the last option, since its balance stays empty.
The Equal levels table goes. A Gemini step uses the model its order row picks, at the row's own effort, or the nearest effort that model has. Why: the maintainer, 2026-12-04, "this is bad, no need for this".
Correction the same day: each cell of the By size table holds a Claude pick and a Gemini pick, each a model and an effort. A Claude source uses the cell's Claude pick, and a Gemini source uses its Gemini pick. The order rows lose their Model dropdown. Why: the maintainer, 2026-12-04, "has to be configured here", about the By size table.
Second correction the same day. Every source has its own By size table, with a model and an effort per stage and size. A Source dropdown above the table picks the source. Six tabs there were too many, the maintainer said on 2026-12-04. This replaces the two picks per cell. Why: the maintainer, 2026-12-04, "for each source, model and effort".
Third correction the same day: the Gemini subscription source may pick the Orchestrator, and its default runs the Orchestrator for L builds only. Why: the maintainer, 2026-12-04, "I want to take advantage of Neon Orchestrator", and the pick is "L builds only".

Then (2026-12-04): The Excluded list goes, and every session picks its model and effort on each source. A model nobody picks needs no excluded list. A session with no cell for a source is a missing feature, not a case to convert between providers. The Jobs card gets the six-source dropdown with Retry and Queue proposal rows, and `set-order exclude` goes. Why: the maintainer, 2026-12-04, "why do we need this if we manually choose what models at what effort and what item size, and what job, run", "the app evolves, it's normal to have hacks and then delete them", and "if something doesn't have a source means it is a missing feature" (sources-1).

Then (2026-12-05, 02:12): Antigravity is a provider equal to Claude, and every source gets the same terms for company data. The one bar is training. A source that trains on what it gets takes no company data. agy runs with its telemetry off, which stops training (a forum reply of 2026-11-30), and the Gemini key is paid. This ends "Company data still goes only to Claude" of 2026-12-04, 13:10. The devboard's company check (`session/company.rs`) goes, and the app gets no switch "Antigravity on job repos". Why: the maintainer, 2026-12-05, "it's an old record, now that we are adding agy as an equal llm provider, terms should be equal for all sources" (topic agy-compat-questions, [agy-compat-1]).

Then (2026-12-05): a runner or job held to one source waits while that source is out or off. It runs on no other source in that time. Only "Order" falls back, down its steps to the subscription. This replaces the fallback of a held row from 2026-11-08, 02:14. Why: a hold then means what it says, and "Order" already gives the fallback the maintainer asked for, by quiz [source-pin-1] on 2026-12-05. The cost is that a held row stops while its source is out, up to 5 hours for Gemini.

Then (2026-12-07): every place names an Antigravity source by its full name, the same words as the Source dropdown, such as "Antigravity Claude subscription refused, rate limit". Was: the Antigravity row and the header cut "Antigravity " off, so the Antigravity Claude pool read "Claude subscription", the label of the Claude Code subscription. Why: the dev chat misread it on 2026-12-07, and the maintainer picked the full name at 15:39 ([agy-names-1]). The cost is that each line is 12 characters longer and repeats the row's name.

Then (2026-12-08). Every source has its own switch, six in all. They replace the master switches for API credit and Antigravity. A table at the top of the Sources card holds them, on the Plan table's grid. Each row has the switch, the source's name and its note, in the order of the Source dropdown. Billing stays on the row of Claude API credit. No session or job runs on a source that is off, and that source fades in the Plan and Build tables. Claude subscription gets a switch too. While it is on, an order still ends on it. While it is off, an Order runner waits like a held runner and reads the switches at each look. With every source off nothing runs, and the doctors of the watchdog wait too. Antigravity Claude API starts off, because `agy` takes no Claude key. A step in the Plan and Build tables shows its source as plain text. Add step lists only the sources that are not in its table, and it hides when none is left. Why: on 2026-12-08 the maintainer asked for a switch per source and a faded row for a source that is off. They also asked that Add step offer only the missing sources (topic source-toggles). The dev chat picked the table, the fallback, the doctors and the default of Antigravity Claude API while the maintainer was away.
Then (2026-12-16): A global `Use` picker overrides the source priority order without changing the saved Plan and Build lists. The picker offers `Auto (priority order)` or any of the six sources, saved as `"pinned"` in `state/sources.json` via `set-order pin <source|auto>`. While a source is pinned, every `Auto` lane and job runs only on that source with no fallback. When a pinned source is paused, off, or out of quota, runners wait until the source opens or `Use` returns to `Auto`. The `Use` picker sits in the `Build usage` header beside a one-click `Auto` reset button. That control stays synced with a matching `Use` row at the top of `Sources`. While pinned, the saved Plan and Build tables show as paused without losing the saved order. Why: the maintainer, 2026-12-16: "I would like, besides priority, to be able to select which source I want to use, like override the automated fallback, I have a lot of usage left in claude and I don't want to play around with the order of the source priority", then picked "ok C" on `~/.pr-watch-dev/mockups/source-override/sheet.png`.
Was: Each runner picks one source: subscription, API credit, cloud or Antigravity; a master switch each for API credit, cloud and Antigravity (2026-10-25).
