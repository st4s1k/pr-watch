// ---------- My PRs: a PR that waits for someone outside GitHub (bin/waitmark.py: the card's "wait") ----------
// The maintainer (2026-10-12), on three PRs of one story green and ready while a question on Slack was open: "we are
// waiting on something to be clarified, but the UI shows green and ready for approvals", then "queue the mark"; and
// (2026-10-16) "yes on the narrower wait": a mark holds the PR it was set on and the PRs stacked on it (m.pr), or
// the whole story (no m.pr); the card has a mark only when it holds that PR.
// On each held PR: over() makes the row's state amber "Waits for Lena", its
// line what for (its first line, cut at 60 characters; the whole text is in the row's hover and in part()) and the link's name ("which markets count as void? · Slack"), the opened card's first sentence
// "Waits for Lena: …" and the panel's word "waits for Lena"; what needs you still opens the card. part() is the
// card's Waits part, the mark's line with Clear (the phone too); item() the ⋯ menu's "Waits for someone…", whose
// small form (who, what, link, and what it holds: this PR and the ones on it, the default, or the whole story) opens in the page's dialog, on the Mac only, once the story is known (pr.wait.ticket:
// none while Jira is asked). Merge's hold is its own line (ui/mergeline/). A PR kept after another of its ticket
// (pr.wait.after, bin/waits/after.py) clears itself once that one merges; one closed unmerged gets its line with
// Clear here. The page's esc, when, ask and toast.
const waitMark = (() => {
  const markOf = pr => (pr.wait || {}).mark;
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const holds = m => m.pr ? `${m.pr.replace("#", " #")} and the PRs on it` : m.ticket;   // what the mark holds
  const anchor = m => `<a href="${esc(m.link)}" target="_blank" rel="noopener" title="${esc(m.link)}">${esc(m.linkName || "link")} ↗</a>`;
  const link = m => m.link ? ` · ${anchor(m)}` : "";
  // who set it and when; nothing for a mark kept without them: an older one says less, never an empty gap
  const setBy = (m, lead, at) => m.by ? `${lead}set by ${m.by}${m.at ? at + when(m.at) : ""}` : "";

  const SHORT = 60;                                     // the row's line: the first line of what, this long at most
  const brief = what => { const one = what.split("\n")[0]; return one.length > SHORT || one !== what ? one.slice(0, SHORT).trimEnd() + "…" : one; };

  // A mark on you (m.yours: bin/waits/) is "Your go", what you do said once: folded under the row, opened its sentence
  const WORDS = {
    theirs: m => ({word: `Waits for ${esc(m.who)}`, panel: `waits for ${m.who}`, say: `Waits for ${m.who}: ${m.what}`}),
    yours: m => ({word: "Your go", panel: "your go", say: `Yours: ${m.what}`, shut: true}),
  };
  function over(pr, s) {                                // s: the state under it; the mark's words and amber over it
    const m = markOf(pr);
    return m ? Object.assign({}, s, {kind: "waiting", colour: "amber", mark: "", line: esc(brief(m.what)) + link(m),
      title: `${m.what}\n${holds(m)} ${m.pr ? "wait" : "waits"} for ${m.yours ? "you" : m.who}${setBy(m, ", ", " at ")}. Merge holds them until it is cleared.`},
      WORDS[m.yours ? "yours" : "theirs"](m)) : s;
  }

  const afterOf = pr => ((pr.wait || {}).after || null);
  const afterLine = pr => (a => a && a.closed ? `<div class="wmline">${esc(a.pr)} closed unmerged`
    + ` · <button class="linkbtn" data-afterclear="${esc(keyOf(pr))}" title="It waits for no other PR: Merge may merge it">Clear</button></div>` : "")(afterOf(pr));
  const said = m => m.yours ? (m.link ? `${anchor(m)} · ` : "") : `<b>${esc(m.who)}</b>: ${esc(m.what)}${link(m)} · `;
  const part = pr => afterLine(pr) + (m => m ? `<div class="wmline">${said(m)}`
    + `<span class="wmby">${esc(holds(m) + setBy(m, " · ", ", "))}</span>`
    + ` · <button class="linkbtn" data-waitclear="${esc(keyOf(pr))}" title="Its PRs wait for nobody: Merge may merge them again">Clear</button></div>` : "")(markOf(pr));

  const item = (pr, local) => local && pr.wait && pr.wait.ticket ? `<button class="linkbtn" data-waitset="${esc(keyOf(pr))}"`
    + ` title="This PR and the ones on it, or every PR of ${esc(pr.wait.ticket)}, turn amber; Merge holds them until you clear it">Waits for someone…</button>` : "";

  const field = (name, label, value, more) => `<label class="wmfield"><span>${label}</span><input name="${name}" value="${esc(value || "")}"`
    + ` autocomplete="off" spellcheck="false" ${more}></label>`;
  const scope = (value, label, on) => `<label class="wmscope"><input type="radio" name="scope" value="${value}"${on ? " checked" : ""}>${label}</label>`;
  async function form(pr) {                             // the dialog: who, what, link, what it holds; Set once who and what are there
    const m = markOf(pr) || {}, ticket = pr.wait.ticket, story = !!m.who && !m.pr;
    const asked = ask({title: "Waits for someone", sub: `The PRs it holds show it, and Merge holds them until you clear it.`,
      body: `<form class="wmform" id="wmForm">${field("who", "Who", m.who, 'maxlength="60" placeholder="A name"')}`
        + field("what", "What", m.what, 'maxlength="300" placeholder="What you wait to hear"')
        + field("link", 'Link <span class="wmopt">optional</span>', m.link, 'type="url" maxlength="2000" placeholder="https://…"')
        + `<div class="wmfield" role="radiogroup"><span>Holds</span>${scope("stack", "This PR and the ones on it", !story)}`
        + `${scope("story", `The whole story <span class="wmopt">${esc(ticket)}</span>`, story)}</div></form>`,
      buttons: [{label: "Cancel", value: "cancel"}, {label: "Set", primary: true, value: "set"}]});
    const box = document.getElementById("wmForm"), set = document.querySelector("#dlgFoot button.primary");
    const filled = () => !!(box.elements.who.value.trim() && box.elements.what.value.trim());
    box.oninput = () => { set.disabled = !filled(); };
    box.onsubmit = e => { e.preventDefault(); if (filled()) set.click(); };
    box.oninput(); box.elements[m.who ? "what" : "who"].focus();
    if (await asked !== "set") return;
    const said = await api.post("/api/waits/set", {ticket, repo: pr.repo, pr: pr.number, who: box.elements.who.value,
      what: box.elements.what.value, link: box.elements.link.value.trim(), story: box.elements.scope.value === "story"}).catch(() => ({ok: false, message: "Not set: the dashboard did not answer"}));
    toast(said.message || (said.ok ? "Set" : "Not set"), !said.ok);
  }

  async function clear(path, body, button) {           // a Clear: the mark's, or the wait for a PR closed unmerged
    button.disabled = true;
    const said = await api.post(path, body).catch(() => ({ok: false, message: "Not cleared: the dashboard did not answer"}));
    toast(said.message || (said.ok ? "Cleared" : "Not cleared"), !said.ok);
    if (!said.ok) button.disabled = false;
  }

  function bind(root, prs) {                            // after the cards are drawn: each Clear and each menu item
    const find = key => prs.find(pr => keyOf(pr) === key);
    root.querySelectorAll("[data-waitclear]").forEach(button => button.onclick = () => (pr => pr && markOf(pr) && clear("/api/waits/clear", {ticket: markOf(pr).ticket, repo: pr.repo, pr: pr.number}, button))(find(button.dataset.waitclear)));
    root.querySelectorAll("[data-afterclear]").forEach(button => button.onclick = () => (pr => pr && afterOf(pr) && clear("/api/waits/after/clear", {repo: pr.repo, pr: pr.number}, button))(find(button.dataset.afterclear)));
    root.querySelectorAll("[data-waitset]").forEach(button => button.onclick = () => (pr => pr && item(pr, true) && form(pr))(find(button.dataset.waitset)));
  }

  return {over, part, item, bind};
})();
