// ---------- My PRs grouped by ticket: a title line per ticket, its PRs' cards under it ----------
// The maintainer, 2026-10-16: "My PRs should be grouped by ticket" (mockups/ticket-card4). One group per ticket, in the
// order of its first card (what needs you first, as the cards' own order): "[ABC-1] Cancel an order   ABC-1 ↗", the count of
// its PRs at the right, then its owner line: who acts first, then the words. A group without a PR session says "You:"
// (amber) and the first card's state word when a card needs you, else "Nothing for you now:" (muted); a ticket
// whose PR Watch session runs says its card's own owner line (bin/tickets/card.py; an amber PR row's own words
// instead: "You: 2 findings", "Nothing for you now: Waits for Lena."), its count with the merged ones ("1 open · 2 merged"), and has its group before
// any PR ("No PR yet"): one that waits for you first, one that works after the groups that need you. A story groups its
// subtasks' PRs: each subtask a muted line, "ABC-2 ↗ · Settle gifts", with its cards under it. PRs that name no ticket
// are the last group, "No ticket". A ticket with one PR is that PR's card (ui/minecard/), its title and key on it; every card
// of a ticket has the Chat button of the ticket's chat in its bar (ui/ticketchat/; a story's subtask card: the story's:
// `card` takes {key, running} as its third argument). The cards are the page's own (mineCard), passed in as `card`; `tickets` is
// bin/tickets/groups.py's {key: {key, story, title, url, card, running, version}} (GET /api/tickets/groups), read by
// ui/tickettab/. Each group is a block with the id "ticket-<KEY>" ("#my-prs/ticket/<KEY>" lights it: ui/cardfocus/).
// A ticket whose session runs is a card instead (ui/groupcard/): its PRs are its row. The page's esc.
const ticketGroups = (() => {
  const noun = n => `${n} ${n === 1 ? "PR" : "PRs"}`;
  const prs = (count, merged = 0) => !merged ? (count ? noun(count) : "No PR yet") : count ? `${count} open \u00b7 ${merged} merged` : `${noun(merged)} merged`;   // merged ones too: the card's count
  const plain = html => { const d = document.createElement("div"); d.innerHTML = html; return d.textContent; };
  const link = (url, key) => `<a class="tglink" href="${esc(url)}" target="_blank" rel="noopener">${esc(key)} ↗</a>`;

  // {key, story, xs: [{pr, s}], subs: Map(subtask key → its xs)} per story, in the order of the first card; "" last
  function gather(shown, tickets) {
    const found = new Map(), none = {key: "", story: "", xs: [], subs: new Map()};
    for (const x of shown) {
      const ticket = x.pr.ticket, story = ticket ? (tickets[ticket] || {}).story || ticket : "";
      const one = story ? found.get(story) || found.set(story, {key: story, story, xs: [], subs: new Map()}).get(story) : none;
      one.xs.push(x);
      if (story && ticket !== story) one.subs.set(ticket, [...(one.subs.get(ticket) || []), x]);
    }
    return {found, none};
  }

  // the sessions without a PR: those that wait for you go first, the others after the groups that need you; a ticket whose PRs
  // all merged (card.over) has no group: a merged PR is done here
  function placed(found, tickets) {
    const alone = Object.values(tickets).filter(t => t.running && !found.has(t.story) && !(t.card || {}).over).map(t =>
      ({key: t.story, story: t.story, xs: [], subs: new Map()}));
    const tone = g => ((tickets[g.key] || {}).card || {}).tone, order = [...found.values()];
    const lead = order.findIndex(g => !g.xs[0].s.needs), at = lead < 0 ? order.length : lead;
    return [...alone.filter(g => tone(g) === "you"), ...order.slice(0, at), ...alone.filter(g => tone(g) !== "you"), ...order.slice(at)];
  }

  // the state of a running card, {owner, say, tone}: a PR row that is amber says it instead ("You: 2 findings", "Nothing for you now:
  // Waits for Lena."), the card's own else
  function owner(g, c) {
    const x = g.xs.find(x => x.s.colour === "amber");
    if (!x || c.tone === "you") return {owner: c.owner, say: c.say, tone: c.tone};   // a question to you keeps its "You: …"
    const gap = ((x.pr.ready || {}).missing || []).find(m => m.owner === "you"), word = plain(x.s.word);
    return x.s.needs ? {owner: "You:", say: gap ? gap.say : word, tone: "you"} : {owner: "Nothing for you now:", say: `${word}.`, tone: ""};
  }

  // the owner line of a group whose session does not run: the first card's state word
  function sentence(g) {
    if (!g.xs.length) return "";
    const first = g.xs[0].s, needs = g.xs.some(x => x.s.needs);
    return `<p class="tgsay">` + (needs ? '<span class="tgown you">You:</span>' : '<span class="tgown">Nothing for you now:</span>')
      + ` <span class="state ${first.colour}">${first.word}</span></p>`;
  }

  const sub = (key, xs, tickets, card, chat) => `<div class="tgsub">${link((tickets[key] || {}).url || "#", key)}${
    (tickets[key] || {}).title ? ` · ${esc(tickets[key].title)}` : ""}</div>` + xs.map(x => card(x, null, chat)).join("");

  function body(g, tickets, card, chat) {
    if (!g.xs.length) return "";                        // its count says "No PR yet"
    const subbed = new Set([...g.subs.values()].flat()), own = g.xs.filter(x => !subbed.has(x));
    return own.map(x => card(x, null, chat)).join("") + [...g.subs].map(([key, xs]) => sub(key, xs, tickets, card, chat)).join("");
  }

  function group(g, tickets, card, local) {
    const info = tickets[g.key] || {key: g.key, title: "", url: "#"}, merged = (info.card || {}).merged || 0;
    if (g.xs.length === 1 && !g.subs.size) {            // one PR: its card is the ticket's, title, key and chat on it
      const one = {key: g.key, title: info.title, url: info.url, card: info.card, running: info.running, local};
      return `<section class="tgroup tgone" id="ticket-${esc(g.key)}" data-ticket="${esc(g.key)}">${card(g.xs[0], one)}</section>`;
    }
    const chat = {key: g.key, running: !!info.running};   // the Chat button of its cards: the ticket's (the story's, for a subtask's)
    if (info.running && info.card) return groupCard.html(g, info, {state: owner(g, info.card), prs: body(g, tickets, card, chat),
      count: prs(g.xs.length, merged), jira: link(info.url, g.key), local});   // its session runs: a card (ui/groupcard/)
    const title = info.title ? `<b>[${esc(g.key)}] ${esc(info.title)}</b>` : `<b>${esc(g.key)}</b>`;
    return `<section class="tgroup" id="ticket-${esc(g.key)}" data-ticket="${esc(g.key)}"><div class="tghead"><div class="tgtitle">${
      title}${link(info.url, g.key)}<span class="tgcount">${prs(g.xs.length, merged)}</span></div>${sentence(g)}</div>${body(g, tickets, card, chat)}</section>`;
  }

  const noTicket = (g, card) => `<section class="tgroup" id="ticket-none" data-ticket=""><div class="tghead"><div class="tgtitle"><b>No ticket</b><span class="tgcount">${
    prs(g.xs.length)}</span></div></div>${g.xs.map(x => card(x)).join("")}</section>`;

  // shown: the page's [{pr, s}] in its order; tickets: GET /api/tickets/groups' "tickets"; card(x): one PR's card (HTML);
  // local: the page runs on the Mac (a card's Open terminal)
  function html(shown, tickets, card, local) {
    const {found, none} = gather(shown, tickets);
    return placed(found, tickets).map(g => group(g, tickets, card, local)).join("") + (none.xs.length ? noTicket(none, card) : "");
  }

  const ex = (number, ticket, s = {}) => ({pr: {repo: "api", number, ticket, title: `Change ${number}`},
    s: Object.assign({word: "Nothing found", colour: "green", needs: false, rank: 5}, s)});
  const fakeCard = x => `<div class="card minecard" data-key="api#${x.pr.number}"><div class="top"><span class="gname">#${x.pr.number} · ${esc(x.pr.title)}</span></div></div>`;
  const info = (key, title, more = {}) => Object.assign({key, story: key, title, url: `https://acme.example/browse/${key}`, card: null, running: false}, more);
  const card = (say, owner, tone) => ({say, owner, tone, steps: []});
  const ASKS = card("answer its question before the build.", "You:", "you");
  const rail = (at, tone, words) => ["Read", "Plan", "Build", "Test", "PR"].map((name, n) => ({name, state: n < at ? "done" : n === at ? tone : "",
    words: words[n] || ""}));
  const running = (more, steps) => info("API-9", "Retention: keep 90 days", {running: true, listed: true, card: Object.assign({word: "PR Watch works", repo: {name: "payments"},
    prs: {full: true}, steps, criteria: [{text: "Partitions older than 90 days are dropped", status: "done"},
    {text: "A locked partition is tried again", status: ""}], empty: "", dialog: null, term: true, stop: true}, more)});
  const STATES = {
    "a ticket with two PRs": {shown: [ex(11, "API-7", {word: "2 findings", colour: "amber", needs: true}), ex(12, "API-7")],
      tickets: {"API-7": info("API-7", "Cancel an order")}},
    "a story and its subtasks": {shown: [ex(21, "API-8"), ex(22, "API-9")],
      tickets: {"API-8": info("API-8", "Pay its refunds", {story: "API-5"}), "API-9": info("API-9", "Tell its users", {story: "API-5"}),
        "API-5": info("API-5", "Cancel an order")}},
    "a session without a PR": {shown: [ex(31, "API-7", {word: "2 findings", colour: "amber", needs: true})],
      tickets: {"API-7": info("API-7", "Cancel an order"), "API-6": info("API-6", "Close the payment check", {running: true, card: ASKS})}},
    "a ticket card that asks you": {shown: [], tickets: {"API-9": running({say: "answer its question before the build.",
      owner: "You:", tone: "you", word: "Waits for you", questions: [{key: "API-9", text: "Keep 90 days for audit tables too?", answer: null, version: "3"}]}, rail(2, "you", ["done", "2 criteria", "yours"]))}},
    "a ticket card with two PRs": {shown: [ex(11, "API-9"), ex(12, "API-9")], tickets: {"API-9": running({say: "its PRs are open, on My PRs.",
      owner: "Nothing for you now:", tone: "run"}, rail(5, "run", ["done", "2 criteria", "done", "done", "done"]))}},
    "a ticket card and a story card": {shown: [ex(11, "API-9"), ex(21, "API-8"), ex(22, "API-7")], tickets: {"API-9": running({say: "its PR is open, on My PRs.",
      owner: "Nothing for you now:", tone: "run"}, rail(5, "run", ["done", "2 criteria", "done", "done", "done"])),
      "API-8": info("API-8", "Pay its refunds", {story: "API-5"}), "API-7": info("API-7", "Tell its users", {story: "API-5"}),
      "API-5": info("API-5", "Cancel an order")}},
    "a story card with a PR that waits for you": {shown: [ex(11, "API-9", {word: "2 findings", colour: "amber", needs: true}), ex(13, "API-9")], tickets: {"API-9": running({
      say: "its draft PR is open, on My PRs.", owner: "Nothing for you now:", tone: "run", merged: 0}, rail(5, "run", ["done", "2 criteria", "done", "done", "done"]))}},
    "a story with merged PRs": {shown: [ex(12, "API-9"), ex(14, "API-9")], tickets: {"API-9": running({say: "its session finishes the delivery in Jira.", owner: "Nothing for you now:", tone: "run",
      merged: 2}, rail(5, "run", ["done", "2 criteria", "done", "done", "done"]))}},
    "no ticket": {shown: [ex(41, "API-7"), ex(42, "")], tickets: {"API-7": info("API-7", "Cancel an order")}},
  };
  const draw = (el, {shown, tickets}) => {
    el.innerHTML = html(shown, tickets, fakeCard, true);
    groupCard.mount(el, tickets, {onAct: async () => ({ok: true})});
  };
  return Object.assign(part("ticketgroups", {kind: "card", note: "My PRs grouped by ticket.", draw, frame: "band mine ticketgroups-frame", states: STATES}), {html, bind: groupCard.bind});
})();
