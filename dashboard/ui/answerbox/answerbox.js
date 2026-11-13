// ---------- answerbox: the box you write or paste an answer in, then send it ----------
// It grows with what you write or paste, up to about 12 lines, then scrolls; up to 20000 characters, so a pasted
// Slack or Jira thread fits as it is. Return adds a line; ⌘Return or Send sends, the hint under it says so. The reason
// a send was refused shows under it, in red. A ticket's card holds it (ui/ticketcard/). The maintainer, 2026-10-13:
// "I might write by hand, or copy a jira or slack thread of comments". Look: mockups/decisions-needed, "Their answer"
// (extra.css .dans2, .dta, .dtafoot, .dhint).
const answerBox = (() => {
  const {html, render, useRef, useLayoutEffect} = htmPreact;
  const LONGEST = 20000;                                // characters: bin/tickets/answer.py's LONGEST
  const HINT = "Write it, or paste the thread as it is. Return adds a line; ⌘Return sends.";
  const grow = box => { box.style.height = "auto"; box.style.height = box.scrollHeight + "px"; };   // CSS caps it

  // text: what it holds at first (your answer a send gave back); why: the reason that send was refused; busy: another
  // press waits, Send too; onSend(text): ⌘Return or Send with words in it; hint, sendLabel: other words for the hint
  // and Send; cancel: a quiet button left of Send (its node); children: what goes between the text and its foot (a question's link: ui/questions/)
  function AnswerBox({text = "", why = "", busy = false, onSend, hint = HINT, sendLabel = "Send", cancel = null, children}) {
    const box = useRef(null);
    useLayoutEffect(() => { box.current.value = text; grow(box.current); }, []);
    const send = () => { const said = box.current.value.trim(); if (said && !busy) onSend(said); };
    const keyed = event => {
      if (event.key === "Enter" && (event.metaKey || event.ctrlKey) && !event.isComposing) { event.preventDefault(); send(); }
    };
    return html`<div class="abox">
      <textarea ref=${box} aria-label="Your answer" placeholder="Your answer" maxlength=${LONGEST}
        onInput=${event => grow(event.currentTarget)} onKeyDown=${keyed}></textarea>
      ${children}
      <div class="abfoot"><span class="abhint">${hint}</span><span class="abacts">${cancel}<button class="small primary" disabled=${busy}
        onClick=${send}>${sendLabel}</button></span></div>
    </div>${why && html`<p class="abwhy" role="alert">${why}</p>`}`;
  }

  const draw = (el, {text = "", why = "", busy = false, onSend = () => {}}) =>
    render(html`<${AnswerBox} text=${text} why=${why} busy=${busy} onSend=${onSend}/>`, el);

  const thread = "Ana 10:42\n(a). ADR-019 is about re-wrapping, a return is different. I'll add a line to it.\n\nSam 10:44\n+1";
  return Object.assign(part("answerbox", {kind: "other", note: "The box you write an answer in.", control: true,
    lacks: {hover: "None. Not checked.", disabled: "None. Not checked."},
    draw, frame: "answerbox-frame", states: {
    normal: {},
    "a pasted thread": {text: thread},
    error: {text: "Both, Voided and Cancelled",
      why: "Its session did not get your answer: the session is gone: no process of it runs"},
    busy: {text: "Both", busy: true},
  }}), {AnswerBox});
})();
