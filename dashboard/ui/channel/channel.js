// ---------- Channel: the box on a My PRs card while its channel is open (bin/channel.py) ----------
// Its name and who joined, each side busy, idle or gone (Claude Code's own session list, bin/presence.py), the latest
// message, the join line with Copy and Close; once closed, why. The card leaves an empty .chan box with data-chan.
const channelUi = (() => {
  const {html, render} = htmPreact;
  const JOINED = {"open session": () => "joined by review", "reopened": () => "joined by review, reopened with its memory",
    "fresh": c => `joined by a new review session with its findings (its own: ${c.joinWhy})`};
  const who = c => JOINED[c.joined] ? JOINED[c.joined](c) : c.left ? "the review left · Open channel brings it back"
    : c.joinWhy ? `nobody joined: ${c.joinWhy}` : "the review is joining…";
  const SIDE = {                                       // a side's state in words: the review listens while it is idle
    busy: () => "busy",
    idle: s => s.alias === "review" ? "idle, listening" : "idle",
    gone: (s, when) => s.since ? `gone since ${when(s.since)}` : "gone",
    none: () => "no session open there",
  };
  const sessionsTitle = s => s.sessions.length > 1   // the repo's side: every session open in its folder
    ? `Claude sessions open in ${s.alias}: ${s.sessions.map(one => `${one.name || "unnamed"} (${one.busy ? "busy" : "idle"})`).join(", ")}`
    : s.sessions.length ? `Claude session ${s.sessions[0].name || "unnamed"}` : "";

  function ChannelBox({channel: c, when, local, onCopy, onClose}) {
    if (c.closed) return html`<div class="chead">Channel <b>${c.name}</b> closed: ${c.closeWhy}${c.noAck.length
      ? ` · no ack from ${c.noAck.join(", ")}` : ""}</div>`;
    if (c.closing) return html`<div class="chead">Channel <b>${c.name}</b> closing… waiting for acks</div>`;
    const ended = c.joined && c.answering === false && !(c.sides && c.sides.length) ? " · its session has ended" : "";
    return html`<div class="chead">Channel <b>${c.name}</b> open · ${who(c)}${ended}</div>
      ${c.sides && c.sides.length > 0 && html`<div class="csides">${c.sides.map((s, i) => html`${i ? " · " : ""}<span
        class=${"cside " + s.state} title=${sessionsTitle(s)}>${s.alias}: ${SIDE[s.state](s, when)}</span>`)}</div>`}
      ${c.last && html`<div class=${"clast" + (c.noAnswer ? " cwait" : "")}>${c.last.text} · ${when(c.last.at)}</div>`}
      <div class="crow"><code>${c.line}</code>${local && html`<button class="linkbtn" data-chan-copy onClick=${onCopy}
        title="Paste it in a Claude session open in this repo: it joins the channel">Copy</button><span class="dot" aria-hidden="true">·</span><button
        class="linkbtn" data-chan-close onClick=${e => onClose(e.currentTarget)} title="Close the channel: a close message, then its file goes, and the review's session closes. It also closes by itself after hours with no message, or when the PR is merged or closed">Close</button>`}</div>`;
  }

  const draw = (el, props) => render(html`<${ChannelBox} ...${props}/>`, el);

  function mount(root, prs, {when, local, copy, close}) {   // each card's box, after the cards are drawn
    root.querySelectorAll(".chan[data-chan]").forEach(el => {
      const pr = prs.find(p => `${p.repo}#${p.number}` === el.dataset.chan);
      if (pr && pr.channel) draw(el, {channel: pr.channel, when, local, onCopy: () => copy(pr.channel.line),
                                      onClose: button => close(pr, button)});
    });
  }

  const at = () => "18:40", none = () => {};
  const open = (more = {}) => ({when: at, local: true, onCopy: none, onClose: none, channel: Object.assign({name: "api-199",
    line: "/open-channel join api-199 api", joined: "open session", answering: true,
    last: {text: "review → api: the open findings of the private review of #199", at: "2026-10-03T15:40:00Z"}}, more)});
  const side = (alias, state, more = {}) => Object.assign({alias, state, since: null, sessions: []}, more);
  return Object.assign(part("channel", {draw, frame: "panel chan", states: {
    "both there": open({sides: [side("review", "idle", {sessions: [{name: "private review api #199", busy: false}]}),
      side("api", "busy", {sessions: [{name: "API-12", busy: true}, {name: "API-7", busy: false}]})]}),
    "the other side gone": open({sides: [side("review", "busy"), side("api", "gone", {since: "2026-10-03T15:40:00Z"})]}),
    "review gone, nobody in the repo": open({sides: [side("review", "gone", {since: "2026-10-03T15:40:00Z"}), side("api", "none")]}),
    "no session list": open({answering: false}),
    "joining": open({joined: null, last: null}),
    "closing": open({closing: "2026-10-03T15:40:00Z"}),
    "review left": open({joined: null, left: 1, joinWhy: "its session ended"}),
    "no answer": open({noAnswer: true, last: {text: "pr-watch → api: no answer from review since 16:23", at: "2026-10-03T15:40:00Z"}}),
    "closed": open({closed: 1, closeWhy: "all fixed at 6bc7a0c", noAck: ["api"]}),
  }}), {mount});
})();
