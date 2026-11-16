// ---------- My PRs: a PR of yours as one card (spec: dev/specs/card-redesign.md) ----------
// Opened: the title row, the step bar (prw draws it: templates/mine_steps.html; ui/minestrip/ draws the tour's), the Not
// ready fold (prw draws it: templates/mine_fold.html; ui/readyfold/ draws the tour's), the push of the fixes, the ticket's
// question (ui/groupcard/ question(): its answer box, drawn by mount(); on a closed card too), the Review row, the bar, whose first button is Chat (it opens the ticket's chat beside the card:
// ui/sidechat/). Closed: the title row and the fold's line. prw draws the title row, the step bar, the fold and whether
// the card is open (ui/mineband/); onRow() puts the rest around them: the review's bar after the title row, what the
// fold's rows open to, the parts at the end. html() draws the whole card for the tour's sample.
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
  // A view gives {when, seconds, span, local, age, button, said, next}, the page's own unless given (view()).
  // read when drawn: the gallery has none
  const view = () => Object.assign(ownerUi.view(), {age: ageHtml, button: (pr, s) => mineButton(pr, s, true), said: reviewMineSaid, next: pushNext});

  // after the title row: the review's bar, only while one runs
  function rail(pr) {
    const b = pr.background;
    return b && b.phase === "reviewing" ? mineRowUi.rail(stageLine.stages(pr, stageProps(pr, "mine")), b.progress,
      queueRow.held(b) ? "paused" : b.asking ? "slow" : "") : "";
  }

  // an opened card's parts after its step bar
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
    return mineMove.under(pr, v) + asked + (c ? groupCard.question(c, t.key) : "") + mineParts.reviewRow(pr, s, v) + bar;
  }

  // a row prw drew (el: ui/mineband/) as the whole card: a one-PR ticket's name on it, the page's parts around its step bar
  function onRow(el, pr, s, t, story, v = view()) {
    const card = el.cloneNode(true);
    if (t) mineRowUi.named(card, pr, t);
    card.querySelector(".top").insertAdjacentHTML("afterend", rail(pr));   // before the step bar prw drew
    if (card.classList.contains("open")) {
      card.insertAdjacentHTML("beforeend", parts(pr, s, t, story, v));
      readyFold.fill(card, pr); readyFold.you(card, pr);   // before the page puts it in place: a body is never drawn after
    } else if (t && t.card) {
      card.insertAdjacentHTML("beforeend", groupCard.question(t.card, t.key));   // the question waits for you: shown closed too
    }
    return card.outerHTML;
  }

  // the whole card drawn here, for the tour's sample: open when it needs you or waits for your call
  function html(pr, s = mineState(pr), t, story, v = view()) {
    const q = pr.queued, inLine = q && !(pr.background && pr.background.phase === "reviewing"), pushing = inLine && q.pushes && q.quietUntil;
    const open = !!s.needs || needsYouUi.count(pr) > 0;
    const fact = pushing && !(q.why === "hours" || (state.watcher || {}).afterHours)   // the wait's end ticks on (tick())
      ? `<span data-minequiet="${esc(q.quietUntil)}" data-short>${esc(s.when.replace(/^#\d+ · /, ""))}</span>` : esc(s.when.replace(/^#\d+( · )?/, ""));
    return `<div class="card minecard s-${s.colour}${open ? " open" : ""}${pr.stale ? " stale" : ""}" id="mine-${esc(pr.repo)}-${pr.number}" data-key="${esc(`${pr.repo}#${pr.number}`)}">`
      + mineRowUi.top(pr, s, {open, ticket: t, fact: open && pr.ready && !mineReady.ownLine(pr) ? "" : readyFold.closed(pr) || fact, call: needsYouUi.tag(pr), time: v.age(pr)})
      + rail(pr) + (open ? mineStrip.html(pr, v, {built: true}) + readyFold.html(pr, v.local) + parts(pr, s, t, story, v) : "") + "</div>";
  }

  return {html, onRow, view};
})();
