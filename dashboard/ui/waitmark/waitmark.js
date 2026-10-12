// ---------- My PRs: a story that waits for someone outside GitHub (bin/waitmark.py: the card's "wait") ----------
// The maintainer (2026-10-12), on three PRs of one story green and ready while a question on Slack was open: "we are
// waiting on something to be clarified, but the UI shows green and ready for approvals", then "queue the mark".
// While its story's mark is set, every PR of the story: over() makes the row's state amber "Waits for Lena", its
// line what for and the link's name ("which markets count as void? · Slack"), the opened card's first sentence
// "Waits for Lena: …" and the panel's word "waits for Lena"; what needs you still opens the card. part() is the
// card's Waits part, the mark's line with Clear (the phone too); item() the ⋯ menu's "Waits for someone…", whose
// small form (who, what, link) opens in the page's dialog, on the Mac only, once the story is known (pr.wait.ticket:
// none while Jira is asked). Merge's hold is its own line (ui/mergeline/). The page's esc, when, ask and toast.
const waitMark = (() => {
  const markOf = pr => (pr.wait || {}).mark;
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const link = m => m.link ? ` · <a href="${esc(m.link)}" target="_blank" rel="noopener" title="${esc(m.link)}">${esc(m.linkName || "link")} ↗</a>` : "";

  function over(pr, s) {                                // s: the state under it; the mark's words and amber over it
    const m = markOf(pr);
    return m ? Object.assign({}, s, {kind: "waiting", word: `Waits for ${esc(m.who)}`, colour: "amber", mark: "",
      panel: `waits for ${m.who}`, say: `Waits for ${m.who}: ${m.what}`, line: esc(m.what) + link(m),
      title: `${m.ticket} waits for ${m.who}, set by ${m.by} at ${when(m.at)}. Merge holds its PRs until it is cleared.`}) : s;
  }

  const part = pr => (m => m ? `<div class="wmline"><b>${esc(m.who)}</b>: ${esc(m.what)}${link(m)}`
    + ` · <span class="wmby">${esc(m.ticket)} · set by ${esc(m.by)}, ${esc(when(m.at))}</span>`
    + ` · <button class="linkbtn" data-waitclear="${esc(keyOf(pr))}" title="Its PRs wait for nobody: Merge may merge them again">Clear</button></div>` : "")(markOf(pr));

  const item = (pr, local) => local && pr.wait && pr.wait.ticket ? `<button class="linkbtn" data-waitset="${esc(keyOf(pr))}"`
    + ` title="Every PR of ${esc(pr.wait.ticket)} turns amber, and Merge holds them until you clear it">Waits for someone…</button>` : "";

  const field = (name, label, value, more) => `<label class="wmfield"><span>${label}</span><input name="${name}" value="${esc(value || "")}"`
    + ` autocomplete="off" spellcheck="false" ${more}></label>`;
  async function form(pr) {                             // the dialog: who, what, link; Set once who and what are there
    const m = markOf(pr) || {}, ticket = pr.wait.ticket;
    const asked = ask({title: "Waits for someone", sub: `Every PR of ${esc(ticket)} shows it, and Merge holds them until you clear it.`,
      body: `<form class="wmform" id="wmForm">${field("who", "Who", m.who, 'maxlength="60" placeholder="A name"')}`
        + field("what", "What", m.what, 'maxlength="300" placeholder="What you wait to hear"')
        + field("link", 'Link <span class="wmopt">optional</span>', m.link, 'type="url" maxlength="2000" placeholder="https://…"') + "</form>",
      buttons: [{label: "Cancel", value: "cancel"}, {label: "Set", primary: true, value: "set"}]});
    const box = document.getElementById("wmForm"), set = document.querySelector("#dlgFoot button.primary");
    const filled = () => !!(box.elements.who.value.trim() && box.elements.what.value.trim());
    box.oninput = () => { set.disabled = !filled(); };
    box.onsubmit = e => { e.preventDefault(); if (filled()) set.click(); };
    box.oninput(); box.elements[m.who ? "what" : "who"].focus();
    if (await asked !== "set") return;
    const said = await api.post("/api/waits/set", {ticket, repo: pr.repo, pr: pr.number, who: box.elements.who.value,
      what: box.elements.what.value, link: box.elements.link.value.trim()}).catch(() => ({ok: false, message: "Not set: the dashboard did not answer"}));
    toast(said.message || (said.ok ? "Set" : "Not set"), !said.ok);
  }

  async function clear(pr, button) {
    button.disabled = true;
    const said = await api.post("/api/waits/clear", {ticket: markOf(pr).ticket, repo: pr.repo, pr: pr.number})
      .catch(() => ({ok: false, message: "Not cleared: the dashboard did not answer"}));
    toast(said.message || (said.ok ? "Cleared" : "Not cleared"), !said.ok);
    if (!said.ok) button.disabled = false;
  }

  function bind(root, prs) {                            // after the cards are drawn: each Clear and each menu item
    const find = key => prs.find(pr => keyOf(pr) === key);
    root.querySelectorAll("[data-waitclear]").forEach(button => button.onclick = () => (pr => pr && markOf(pr) && clear(pr, button))(find(button.dataset.waitclear)));
    root.querySelectorAll("[data-waitset]").forEach(button => button.onclick = () => (pr => pr && item(pr, true) && form(pr))(find(button.dataset.waitset)));
  }

  return {over, part, item, bind};
})();
