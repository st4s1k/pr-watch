// ---------- answerbook: what your presses on a ticket did, one book for every card ----------
// A ticket's card on My tickets (ui/mytickets/) and on My PRs (ui/groupcard/) share it, so a press, its refusal and
// your sent answer have one owner. A press waits for its answer {ok, message}; one at a time. A refused one keeps its
// reason for a minute; a sent answer is kept with the question's words while its card folds or draws again. Each
// screen that shows the book gives it its redraw with watch(draw).
const answerBook = (() => {
  const refused = {};                                   // {key: {why, until}} of a press the server refused: a minute
  const sent = {};                                      // {key: {text, asked, why, done}}: your answer to the question asked,
                                                        // on its way (no why), refused, or sent (done: until when it shows)
  const draws = [];
  let pressing = "";                                    // the key whose press waits for its answer
  const drawAgain = () => draws.forEach(draw => draw());

  const watch = draw => { draws.push(draw); };
  const busy = () => pressing;
  const why = key => (refused[key] || {}).until > Date.now() ? refused[key].why : "";
  // a thunk: its answer {ok, message when not}; then(): after a press that went
  const press = (key, act, onAct, more, then) => async () => {
    if (pressing) return {ok: false, message: "Another press is on its way"};
    pressing = key; delete refused[key]; drawAgain();
    const got = await onAct(key, act, more).catch(failure => ({ok: false, message: failure.message || "no answer"}));
    const reason = got.ok ? "" : got.message || (act === "start" ? "Start was refused" : "refused");
    if (reason) refused[key] = {why: reason, until: Date.now() + 60e3};
    pressing = ""; drawAgain();
    if (got.ok && then) then();
    return {ok: !reason, message: reason};
  };
  const sendAnswer = onAct => async (q, text) => {      // Send on a card, to the question of q.key: the box goes at once
    const key = q.key, asked = q.text;
    sent[key] = {text, asked};
    const got = await press(key, "answer", onAct, {text})();
    if (got.ok) sent[key] = {text, asked, done: Date.now() + 60e3};   // kept a minute: the card says it until its read drops the question
    else sent[key] = {text, asked, why: got.message};
    drawAgain();
  };
  const markRound = onAct => (q, marks) => press(q.key, "mark", onAct, {marks})();   // Accept, Write your own, Accept all: the answer {ok}
  const sentFor = q => {                                // your answer to a card's question, if it still asks it
    const yours = sent[q.key];
    return yours && yours.asked === q.text && !(yours.done < Date.now()) ? yours : null;
  };
  return {watch, busy, why, press, sendAnswer, markRound, sentFor};
})();
