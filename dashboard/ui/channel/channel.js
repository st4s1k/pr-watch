// ---------- Channel: the box on a My PRs card while its channel is open (bin/channel.py) ----------
// Its name and who joined, each side busy, idle or gone (Claude Code's own session list, bin/presence.py), the latest
// message, the join line with Copy and Close; once closed, why. The card leaves an empty .chan box with data-chan.
// Open channel, Send to channel on a finding and Send all to channel at the card's foot (bin/channelsend.py): a press
// that opens a channel copies its join line at once. Which Claude session on the PR's branch pr-watch tells
// (bin/devtell.py): a picker when several are there, Stop telling and Tell again. The page's esc, when, span,
// secondsSince, state, acted, act, render, toast and copyText.
const channelUi = (() => {
  const {html, render: paint} = htmPreact;   // render(): the page's, after a press
  const JOINED = {"open session": () => "joined by review", "reopened": () => "joined by review, reopened with its memory",
    "fresh": c => `joined by a new review session with its findings (its own: ${c.joinWhy})`,
    "not sent": c => c.joinWhy};                        // its join line sits in its window: never "joined"
  const who = c => JOINED[c.joined] ? JOINED[c.joined](c) : c.left ? "the review left · Open channel brings it back"
    : c.joinWhy ? `nobody joined: ${c.joinWhy}` : "the review is joining…";
  const LISTENS = {true: "idle, listening", false: "idle, not watching"};   // the review's watch of the file runs, or not
  const SIDE = {                                       // a side's state in words
    busy: () => "busy",
    idle: s => LISTENS[s.watching] || "idle",
    gone: (s, when) => s.since ? `gone since ${when(s.since)}` : "gone",
    none: () => "no session open there",
  };
  const sessionsTitle = s => s.sessions.length > 1   // the repo's side: every session open in its folder
    ? `Claude sessions open in ${s.alias}: ${s.sessions.map(one => `${one.name || "unnamed"} (${one.busy ? "busy" : "idle"})`).join(", ")}`
    : s.sessions.length ? `Claude session ${s.sessions[0].name || "unnamed"}` : "";

  const TOLD = {held: t => ` · waiting for your approval in ${t.name}`, "not delivered": () => " · not delivered",
    failed: t => ` · not sent: ${t.told.notice}`};      // what came of the last message (bin/devtell.py)
  const told = (t, when) => `told ${when(t.told.at)} (${t.told.what})` + (TOLD[t.told.status] || (() => ""))(t);
  const TELL = {                                       // who pr-watch tells, in words
    off: (t, when) => "Auto-fix off for this PR: nothing is sent by itself" + (t.told ? ` · ${t.name}, by Send: ${told(t, when)}` : ""),
    none: t => `No Claude session on ${t.branch}: the next one you open there is told at its first prompt`,
    telling: (t, when) => `Telling ${t.name} (${t.busy ? "busy" : "idle"})` + (t.told ? " · " + told(t, when) : ""),
    stopped: t => `Not telling ${t.name}: stopped on this card`,
    "no messaging": t => `${t.name} on ${t.branch} has no session messaging (an older Claude Code): it is told at its next prompt`,
  };
  const again = t => t.state === "stopped" || t.state === "telling" && t.told && /failed|not delivered/.test(t.told.status);
  const picker = (t, group, since, onTell) => html`<div class="cpick" role="radiogroup" aria-label=${`Claude sessions on ${t.branch}`}>
    ${t.sessions.map(one => html`<label class=${"cpickrow" + (one.session === t.session ? " on" : "")}><input type="radio"
      name=${group} checked=${one.session === t.session} onChange=${() => onTell("pick", one)}/><span><b>${one.name}</b>
      <span class="cpickstate">${one.busy ? "busy" : "idle"}${one.since ? " " + since(one.since) : ""}</span>
      ${one.asked && html`<i>"${one.asked}"</i>`}</span></label>`)}</div>`;

  function ChannelBox({channel: c, when, since = () => "", local, onCopy, onClose, onTell = () => {}}) {
    if (c.closed) return html`<div class="chead">Channel <b>${c.name}</b> closed: ${c.closeWhy}${c.noAck.length
      ? ` · no ack from ${c.noAck.join(", ")}` : ""}</div>`;
    if (c.closing) return html`<div class="chead">Channel <b>${c.name}</b> closing… waiting for acks</div>`;
    const ended = c.joined && c.answering === false && !(c.sides && c.sides.length) ? " · its session has ended" : "";
    return html`<div class="chead">Channel <b>${c.name}</b> open · ${who(c)}${ended}</div>
      ${c.sides && c.sides.length > 0 && html`<div class="csides">${c.sides.map((s, i) => html`${i ? " · " : ""}<span
        class=${"cside " + s.state} title=${sessionsTitle(s)}>${s.alias}: ${SIDE[s.state](s, when)}</span>`)}</div>`}
      ${c.tell && html`<div class=${"ctell " + c.tell.state}>${TELL[c.tell.state](c.tell, when)}</div>`}
      ${local && c.tell && c.tell.sessions && picker(c.tell, "tell-" + c.name, since, onTell)}
      ${c.last && html`<div class=${"clast" + (c.noAnswer ? " cwait" : "")}>${c.last.text} · ${when(c.last.at)}</div>`}
      <div class="crow"><code>${c.line}</code>${local && c.tell && c.tell.state === "telling" && !again(c.tell) && html`<button
        class="linkbtn" data-chan-tell="stop" onClick=${() => onTell("stop", c.tell)} title="pr-watch tells this session nothing more about this PR, and says so to it">Stop telling ${c.tell.name}</button><span class="dot" aria-hidden="true">·</span>`}${local && c.tell && again(c.tell) && html`<button
        class="linkbtn" data-chan-tell="again" onClick=${() => onTell("again", c.tell)} title="pr-watch tells this session the open findings again, then each new message">Tell ${c.tell.name} again</button><span class="dot" aria-hidden="true">·</span>`}${local && html`<button class="linkbtn" data-chan-copy onClick=${onCopy}
        title="Paste it in a Claude session open in this repo: it joins the channel">Copy</button><span class="dot" aria-hidden="true">·</span><button
        class="linkbtn" data-chan-close onClick=${e => onClose(e.currentTarget)} title="Close the channel: a close message, then its file goes, and the review's session closes. It also closes by itself after hours with no message, or when the PR is merged or closed">Close</button>`}</div>`;
  }

  const draw = (el, props) => paint(html`<${ChannelBox} ...${props}/>`, el);

  const since = at => span(secondsSince(at));          // the page's: "25 min"
  const tell = (pr, what, one) => act("channel-tell", null, {repo: pr.repo, pr: pr.number, do: what, session: one.session, name: one.name});
  function mount(root, prs, {when, local, copy, close}) {   // each card's box, after the cards are drawn
    root.querySelectorAll(".chan[data-chan]").forEach(el => {
      const pr = prs.find(p => `${p.repo}#${p.number}` === el.dataset.chan);
      if (pr && pr.channel) draw(el, {channel: pr.channel, when, since, local, onCopy: () => copy(pr.channel.line),
                                      onClose: button => close(pr, button), onTell: (what, one) => tell(pr, what, one)});
    });
  }

  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const opens = c => !c || !!c.closing || !!c.closed;   // a press opens a channel: its join line is copied
  const inChannel = (pr, f) => !!(pr.autoFix && pr.autoFix.on)   // its Auto-fix off: nobody is told by itself, so
    && !opens(pr.channel) && (pr.channel.sent || {})[f.id];   // Send stays (it tells your session); else: not answered
  function sendButton(pr, finding, local) {             // "in api-199 since 20:58" until the channel answers it
    if (!local || finding.mark) return "";
    const c = pr.channel, at = inChannel(pr, finding);
    return `<button class="linkbtn${at ? " fsent" : ""}" data-chan-send="${esc(keyOf(pr))}" data-id="${esc(finding.id)}" title="${at
      ? "In the channel, not answered yet: a press sends nothing"
      : opens(c) ? "Opens a channel with this finding alone and copies its join line; the review joins to answer"
      : `Into channel ${esc(c.name)}, from the review`}">${at ? `in ${esc(c.name)} since ${esc(when(at))}` : "Send to channel"}</button>`;
  }
  function sendAllButton(pr, local) {                   // the card's foot: the open findings not in the channel
    if (!local || pr.review.findings.every(f => f.mark || inChannel(pr, f))) return "";
    return `<button class="linkbtn" data-chan-send="${esc(keyOf(pr))}" title="${opens(pr.channel)
      ? "Opens a channel with the open findings and copies its join line; the review joins to answer"
      : `The open findings not sent yet, into ${esc(pr.channel.name)} in one message`}">Send all to channel</button>`;
  }

  // Open channel or Send to channel: the join line is copied at once when the press opens a channel (the clipboard
  // waits for the answer, still inside the click)
  async function press(button) {
    const key = button.dataset.chanOpen || button.dataset.chanSend, [repo, pr] = key.split("#");
    if (button.disabled) return;
    button.disabled = true; acted++;
    const id = button.dataset.id, sending = !!button.dataset.chanSend;
    const card = (state.myPrs || []).find(p => keyOf(p) === key) || {}, copies = !sending || opens(card.channel);
    const asked = api.post("/api/action", {action: sending ? "channel-send" : "channel-open", repo, pr: Number(pr), ...(id ? {id} : {})});
    let copied = false;
    try {
      if (copies && window.ClipboardItem && navigator.clipboard && navigator.clipboard.write) {
        const line = asked.then(body => { if (!body.ok || !body.line || sending && !body.opened) throw new Error(body.message || "not opened"); return body.line; });
        await navigator.clipboard.write([new ClipboardItem({"text/plain": line.then(text => new Blob([text], {type: "text/plain"}))})]);
        copied = true;
      }
    } catch (e) { /* no clipboard access, or nothing to copy: copyText's way below */ }
    let body;
    try { body = await asked; } catch (e) { button.disabled = false; toast("Action failed: the dashboard did not answer", true); return; }
    if (body.status) { state = body.status; render(); }
    button.disabled = false;
    if (!body.ok) return toast(body.message, true);
    if (copied || sending && !body.opened) toast(body.message); else copyText(body.line, "the join line");
  }
  function bind(root) {
    root.querySelectorAll("[data-chan-open], [data-chan-send]").forEach(button => button.onclick = () => press(button));
  }

  const at = () => "18:40", none = () => {};
  const open = (more = {}) => ({when: at, local: true, onCopy: none, onClose: none, channel: Object.assign({name: "api-199",
    line: "/open-channel join api-199 api", joined: "open session", answering: true,
    last: {text: "review → api: the open findings of the private review of #199", at: "2026-10-03T15:40:00Z"}}, more)});
  const side = (alias, state, more = {}) => Object.assign({alias, state, since: null, sessions: []}, more);
  const telling = (state, more = {}) => Object.assign({state, branch: "feature/retry", name: "API-12", session: "s1", busy: false, told: null}, more);
  return Object.assign(part("channel", {draw, frame: "panel chan", states: {
    "both there": open({sides: [side("review", "idle", {watching: true, sessions: [{name: "private review api #199", busy: false}]}),
      side("api", "busy", {sessions: [{name: "API-12", busy: true}, {name: "API-7", busy: false}]})]}),
    "the other side gone": open({sides: [side("review", "busy"), side("api", "gone", {since: "2026-10-03T15:40:00Z"})]}),
    "review gone, nobody in the repo": open({sides: [side("review", "gone", {since: "2026-10-03T15:40:00Z"}), side("api", "none")]}),
    "no session list": open({answering: false}),
    "joining": open({joined: null, last: null}),
    "join not sent": open({joined: "not sent", joinWhy: "the review was not told to join: Open terminal and press Enter",
      sides: [side("review", "idle", {watching: false}), side("api", "busy")]}),
    "closing": open({closing: "2026-10-03T15:40:00Z"}),
    "review left": open({joined: null, left: 1, joinWhy: "its session ended"}),
    "no answer": open({noAnswer: true, last: {text: "pr-watch → api: no answer from review since 16:23", at: "2026-10-03T15:40:00Z"}}),
    "closed": open({closed: 1, closeWhy: "all fixed at 6bc7a0c", noAck: ["api"]}),
    "telling your session": open({tell: telling("telling", {told: {at: "2026-10-03T15:41:00Z", what: "f1, f2", status: "delivered"}})}),
    "several on the branch": Object.assign(open({tell: telling("telling", {busy: true, sessions: [
      {session: "s1", name: "API-12", busy: true, since: null, asked: "fix the retry loop and rerun the tests"},
      {session: "s2", name: "API-7", busy: false, since: "2026-10-03T15:15:00Z", asked: "amend the upload limit"}]})}),
      {since: () => "25 min"}),
    "no session on the branch": open({tell: {state: "none", branch: "feature/retry"}}),
    "auto-fix off": open({tell: {state: "off", branch: "feature/retry"}}),
    "held for approval": open({tell: telling("telling", {told: {at: "2026-10-03T15:41:00Z", what: "f1", status: "held"}})}),
    "not delivered": open({tell: telling("telling", {told: {at: "2026-10-03T15:41:00Z", what: "f1", status: "not delivered"}})}),
    "stopped": open({tell: telling("stopped")}),
  }}), {mount, bind, sendButton, sendAllButton});
})();
