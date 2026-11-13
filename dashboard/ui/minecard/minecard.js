// ---------- My PRs: a PR of yours as one card (spec: dev/specs/card-redesign.md) ----------
// Opened: the title row, the step bar (prw draws it: templates/mine_steps.html; ui/minestrip/ draws the tour's), the Not
// ready fold (prw draws it: templates/mine_fold.html; ui/readyfold/ draws the tour's), the push of the fixes, the ticket's
// question, the Review row, the bar, whose first button is Chat (it opens the ticket's chat beside the card:
// ui/sidechat/). Closed: the title row and the fold's line. prw draws the title row, the step bar, the fold and whether
// the card is open (ui/mineband/); onRow() puts the rest around them: the review's bar after the title row, what the
// fold's rows open to, the parts at the end. html() draws the whole card for the tour's sample.
// t, given for a ticket with one PR (ui/ticketgroups/): {key, title, url, card, running, local}: its title
// and key's link on the row, Open terminal and Stop in its ⋯ menu. story: {key, running} of the group, for a card of a several-PR
// ticket or a story's subtask (the chat is the group's); a PR with no ticket has no Chat.
const mineCard = (() => {
  // after the title row: the review's bar, only while one runs
  function rail(pr) {
    const b = pr.background;
    return b && b.phase === "reviewing" ? mineRowUi.rail(stageLine.stages(pr, stageProps(pr, "mine")), b.progress,
      queueRow.held(b) ? "paused" : b.asking ? "slow" : "") : "";
  }

  // an opened card's parts after its step bar
  function parts(pr, s, t, story) {
    const key = `${pr.repo}#${pr.number}`, r = pr.review, b = pr.background, running = b && b.phase === "reviewing";
    const c = t && t.card, team = teamUi.open(pr).length > 0, fix = autofixUi.slot(pr, LOCAL_PAGE), copyAll = !running && (anyOpen(r) || team)
      ? [`<button class="linkbtn" data-copy="${esc(key)}" title="The open findings as text, to paste into a session open in this repo">Copy all as prompt${ICON.robot}</button>`,
        anyOpen(r) && threadUi.sendAllButton(pr, LOCAL_PAGE)] : [];
    const session = sessionLine.buttons(pr);            // the last line: Auto-fix and Auto-push left; Review now right, the rest in ⋯
    const ticket = c ? [t.local && c.term && groupCard.terminal(t.key, "linkbtn"), c.stop && groupCard.stop(t.key, "linkbtn danger")] : [];   // ui/groupcard/
    const {key: chatKey, running: chatRuns} = t || story || {};
    const chat = chatKey ? groupCard.chat(chatKey, chatRuns) : "";   // ui/groupcard/
    const bar = cardBar.html(key, {left: fix, main: chat + mineButton(pr, s, true) + session.main + stateMap.prLink(pr),
      more: [...copyAll, ...session.more, ...tellingUi.items(pr, LOCAL_PAGE), waitMark.item(pr, LOCAL_PAGE), ...ticket]});
    const asked = c && c.dialog ? mineParts.part("In its window", groupCard.asked(c)) : "";
    return mineMove.under(pr) + asked + mineParts.reviewRow(pr, s) + bar;
  }

  // a row prw drew (el: ui/mineband/) as the whole card: a one-PR ticket's name on it, the page's parts around its step bar
  function onRow(el, pr, s, t, story) {
    const card = el.cloneNode(true);
    if (t) mineRowUi.named(card, pr, t);
    card.querySelector(".top").insertAdjacentHTML("afterend", rail(pr));   // before the step bar prw drew
    if (card.classList.contains("open")) {
      card.insertAdjacentHTML("beforeend", parts(pr, s, t, story));
      readyFold.fill(card, pr); readyFold.you(card, pr);   // before the page puts it in place: a body is never drawn after
    }
    return card.outerHTML;
  }

  // the whole card drawn here, for the tour's sample: open when it needs you or waits for your call
  function html(pr, s = mineState(pr), t, story) {
    const q = pr.queued, inLine = q && !(pr.background && pr.background.phase === "reviewing"), pushing = inLine && q.pushes && q.quietUntil;
    const open = !!s.needs || needsYouUi.count(pr) > 0;
    const fact = pushing && !(q.why === "hours" || (state.watcher || {}).afterHours)   // the wait's end ticks on (tick())
      ? `<span data-minequiet="${esc(q.quietUntil)}" data-short>${esc(s.when.replace(/^#\d+ · /, ""))}</span>` : esc(s.when.replace(/^#\d+( · )?/, ""));
    return `<div class="card minecard s-${s.colour}${open ? " open" : ""}${pr.stale ? " stale" : ""}" id="mine-${esc(pr.repo)}-${pr.number}" data-key="${esc(`${pr.repo}#${pr.number}`)}">`
      + mineRowUi.top(pr, s, {open, ticket: t, fact: open && pr.ready && !mineReady.ownLine(pr) ? "" : readyFold.closed(pr) || fact, call: needsYouUi.tag(pr), time: ageHtml(pr)})
      + rail(pr) + (open ? mineStrip.html(pr, undefined, {built: true}) + readyFold.html(pr) + parts(pr, s, t, story) : "") + "</div>";
  }

  return {html, onRow};
})();
