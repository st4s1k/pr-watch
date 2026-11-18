// ---------- My PRs: a PR of yours as one card (spec: dev/specs/card-redesign.md) ----------
// Opened: the title row, the step bar (prw draws it: templates/mine_steps.html; ui/minestrip/ draws the tour's), the Not
// ready fold (prw draws it: templates/mine_fold.html; ui/readyfold/ draws the tour's), the push of the fixes, the ticket's
// question (ui/groupcard/ question(): its answer box, drawn by mount(); on a closed card too), the Review row (prw draws it:
// templates/mine_review.html), the bar, whose first button is Chat (it opens the ticket's chat beside the card:
// ui/sidechat/). Closed: the title row and the fold's line. prw draws the title row, the step bar, the fold, the Review
// row and whether the card is open (ui/mineband/); onRow() puts the rest around them: the review's bar after the title
// row, the parts before the Review row, the bar last, the running steps and What it did ›'s pass in the Review row.
// html() draws the whole card for the tour's sample, with no Review row.
// t, given for a ticket with one PR (ui/ticketgroups/): {key, title, url, card, running, local}: its title
// and key's link on the row, Open terminal and Stop in its ⋯ menu. story: {key, running} of the group, for a card of a several-PR
// ticket or a story's subtask (the chat is the group's); a PR with no ticket has no Chat.
function anyOpen(r) { return !!r && (r.findings || []).some(f => !f.mark); }   // a review with a finding not marked yet
// one colour and one word per state, on the card's edge and first line; what needs you first (the maintainer: "myprs
// are too crammed, it's blending everything together color-wise as well"). prw works it out, as plain text
// (pr.mineState: crates/features/cards/src/minestate.rs), where a queued PR waits included; here it only becomes
// HTML: the word with its icon, and a wait mark's line with its link (ui/waitmark/)
const MINE_ICON = {spinner: () => ICON.spinner, pause: () => queueRow.PAUSE};
function mineState(pr) {                                // {kind, word, colour, rank, needs, when, mark, line, title, panel, say, shut}
  const s = pr.mineState;
  return Object.assign({}, s, {word: (s.icon ? MINE_ICON[s.icon]() : "") + esc(s.word), line: s.line ? esc(s.line.text) + waitMark.link(s.line) : ""});
}
const mineCard = (() => {
  // A view gives {when, seconds, span, local, age, button, said}, the page's own unless given (view()).
  // read when drawn: the UI kit has none
  const view = () => Object.assign(ownerUi.view(), {age: ageHtml, button: (pr, s) => mineButton(pr, s, true), said: reviewMineSaid});

  // after the title row: the review's bar, only while one runs
  function rail(pr) {
    const b = pr.background;
    return b && b.phase === "reviewing" ? mineRowUi.rail(stageLine.stages(pr, stageProps(pr, "mine")), b.progress,
      queueRow.held(b) ? "paused" : b.asking ? "slow" : "") : "";
  }

  // an opened card's page parts: before, what comes before the Review row (the move line, the window, the question, the
  // refused Review now); bar, the card's last line
  function parts(pr, s, t, story, v) {
    const key = `${pr.repo}#${pr.number}`, r = pr.review, b = pr.background, running = b && b.phase === "reviewing";
    const c = t && t.card, team = teamUi.open(pr).length > 0, fix = autofixUi.slot(pr, v.local), copyAll = !running && (anyOpen(r) || team)
      ? [`<button class="linkbtn" data-copy="${esc(key)}" title="The open findings as text, to paste into a session open in this repo">Copy all as prompt${ICON.robot}</button>`,
        anyOpen(r) && threadUi.sendAllButton(pr, v.local)] : [];
    const session = sessionLine.buttons(pr);            // the last line: Auto-fix and Auto-push left; Review now right, the rest in ⋯
    const ticket = c ? [t.local && c.term && groupCard.terminal(t.key, "linkbtn"), c.stop && groupCard.stop(t.key, "linkbtn danger")] : [];   // ui/groupcard/
    const {key: chatKey, running: chatRuns} = t || story || {};
    const chat = chatKey ? groupCard.chat(chatKey, chatRuns) : "";   // ui/groupcard/
    const bar = cardBar.html(key, {left: fix, main: chat + v.button(pr, s) + session.main + stateMap.prLink(pr),
      more: [...copyAll, ...session.more, ...tellingUi.items(pr, v.local), waitMark.item(pr, v.local), ...ticket]});
    const asked = c && c.dialog ? mineParts.part("In its window", groupCard.asked(c)) : "";
    const said = v.said[key], refused = said ? `<div class="bgline refused"><span class="meta">${esc(said)}</span></div>` : "";
    return {before: mineMove.under(pr, v) + asked + (c ? groupCard.question(c, t.key) : "") + refused, bar};
  }

  // the Review row prw drew: its running steps follow the stream (a band one status behind may show them with no session
  // now), and What it did › opens the pass kept here
  function fillReview(card, pr) {
    const key = `${pr.repo}#${pr.number}`, b = pr.background, steps = card.querySelector("[data-mine-steps]");
    if (steps && b && b.phase === "reviewing") steps.outerHTML = cardSteps.running(key, b.progress);   // the band can be one status behind: no session now, no steps to draw
    const done = b && b.phase === "reviewing" ? null : (b || pr.past || {}).reviewed;
    if (done && (done.steps || []).length) cardSteps.keep(key, done, pr.review && pr.current ? stageLine.found((pr.review.findings || []).length) : null);
  }

  // a row prw drew (el: ui/mineband/) as the whole card: a one-PR ticket's name on it, the page's parts around its step bar
  function onRow(el, pr, s, t, story, v = view()) {
    const card = el.cloneNode(true);
    if (t) mineRowUi.named(card, pr, t);
    card.querySelector(".top").insertAdjacentHTML("afterend", rail(pr));   // before the step bar prw drew
    if (card.classList.contains("open")) {
      const {before, bar} = parts(pr, s, t, story, v), review = card.querySelector(":scope > .mreview");
      if (review) review.insertAdjacentHTML("beforebegin", before); else card.insertAdjacentHTML("beforeend", before);
      card.insertAdjacentHTML("beforeend", bar);
      fillReview(card, pr);
      readyFold.you(card, pr);   // before the page puts it in place
    } else if (t && t.card) {
      card.insertAdjacentHTML("beforeend", groupCard.question(t.card, t.key));   // the question waits for you: shown closed too
    }
    return card.outerHTML;
  }

  // the whole card drawn here, for the tour's sample: open when it needs you or waits for your call, with no Review row
  function html(pr, s = mineState(pr), t, story, v = view()) {
    const q = pr.queued, inLine = q && !(pr.background && pr.background.phase === "reviewing"), pushing = inLine && q.pushes && q.quietUntil;
    const open = !!s.needs || needsYouUi.count(pr) > 0, {before, bar} = open ? parts(pr, s, t, story, v) : {before: "", bar: ""};
    const fact = pushing && !(q.why === "hours" || (state.watcher || {}).afterHours)   // the wait's end ticks on (tick())
      ? `<span data-minequiet="${esc(q.quietUntil)}" data-short>${esc(s.when.replace(/^#\d+ · /, ""))}</span>` : esc(s.when.replace(/^#\d+( · )?/, ""));
    return `<div class="card minecard s-${s.colour}${open ? " open" : ""}${pr.stale ? " stale" : ""}" id="mine-${esc(pr.repo)}-${pr.number}" data-key="${esc(`${pr.repo}#${pr.number}`)}">`
      + mineRowUi.top(pr, s, {open, ticket: t, fact: open && pr.ready && !mineReady.ownLine(pr) ? "" : readyFold.closed(pr) || fact, call: needsYouUi.tag(pr), time: v.age(pr)})
      + rail(pr) + (open ? mineStrip.html(pr, v, {built: true}) + readyFold.html(pr, v.local) + before + bar : "") + "</div>";
  }

  return {html, onRow, view};
})();
