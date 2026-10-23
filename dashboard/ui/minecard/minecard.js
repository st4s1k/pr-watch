// ---------- My PRs: a PR of yours as one card (spec: dev/specs/card-redesign.md) ----------
// Opened: the title row, the step bar (ui/minestrip/, Built first), whose move, the ticket's question, the parts
// (ui/mineparts/), the Review row, the chat, the bar. t, given for a ticket with one PR (ui/ticketgroups/): {key, title,
// url, card, running, local}: its title and key's link on the row, Open terminal and Stop in its ⋯ menu.
const mineCard = (() => {
  function html(pr, s = mineState(pr), t) {
    const key = `${pr.repo}#${pr.number}`, r = pr.review, b = pr.background, q = pr.queued, moveRow = mineMove.row(pr, s);
    const running = b && b.phase === "reviewing", inLine = q && !running, pushing = inLine && q.pushes && q.quietUntil, open = mineOpen(pr, s);
    const fact = pushing && !(q.why === "hours" || (state.watcher || {}).afterHours)   // the wait's end ticks on (tick())
      ? `<span data-minequiet="${esc(q.quietUntil)}" data-short>${esc(s.when.replace(/^#\d+ · /, ""))}</span>` : esc(s.when.replace(/^#\d+( · )?/, ""));
    const c = t && t.card, team = teamUi.open(pr).length > 0, fix = autofixUi.slot(pr, LOCAL_PAGE), copyAll = !running && (anyOpen(r) || team)
      ? [`<button class="linkbtn" data-copy="${esc(key)}" title="The open findings as text, to paste into a session open in this repo">Copy all as prompt${ICON.robot}</button>`,
        anyOpen(r) && threadUi.sendAllButton(pr, LOCAL_PAGE)] : [];
    const session = sessionLine.buttons(pr);            // the last line: Auto-fix and Auto-push left; Review now right, the rest in ⋯
    const ticket = c ? [t.local && c.term && groupCard.terminal(t.key, "linkbtn"), c.stop && groupCard.stop(t.key, "linkbtn")] : [];   // ui/groupcard/
    const bar = open ? cardBar.html(key, {left: fix, main: mineButton(pr, s, true) + session.main,
      more: [...copyAll, ...session.more, ...tellingUi.items(pr, LOCAL_PAGE), waitMark.item(pr, LOCAL_PAGE), ...ticket]}) : "";
    const rail = running ? mineRowUi.rail(stageLine.stages(pr, stageProps(pr, "mine")), b.progress,   // only while it runs
      queueRow.held(b) ? "paused" : b.asking ? "slow" : "") : "";
    const asked = c && c.dialog ? mineParts.part("In its window", groupCard.asked(c)) : "";
    const chat = t ? mineParts.part("Chat", `<div class="tgchat" data-chat="${esc(t.key)}"${t.running ? ' data-running="1"' : ""}></div>`) : "";
    return `<div class="card minecard s-${(moveRow || s).colour}${open ? " open" : ""}${pr.stale ? " stale" : ""}" id="mine-${esc(pr.repo)}-${pr.number}" data-key="${esc(key)}">`
      + mineRowUi.top(pr, moveRow || s, {open, ticket: t, fact: moveRow ? "" : esc(mineReady.row(pr, when)) || fact, call: needsYouUi.tag(pr), time: ageHtml(pr)}) + rail
      + (open ? mineStrip.html(pr, undefined, {map: true, built: true}) + mineReady.line(pr, when) + mineMove.slot(pr) + asked
        + mineParts.html(pr, s) + mineParts.reviewRow(pr, s) + chat + bar : "") + "</div>";
  }

  return {html};
})();
