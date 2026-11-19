// ---------- api: the page's one way to the server ----------
// The token, and get / post with it. Components reach the server only through here (the guard test holds them to it);
// a test swaps api.get or api.post.
const TOKEN = (() => {                                  // on the phone: out of the address and its history, kept in this tab
  const given = new URLSearchParams(location.search).get("t");
  if (/^(127\.0\.0\.1|localhost)$/.test(location.hostname)) return given;
  try {
    if (given) {
      sessionStorage.setItem("pr-watch-token", given);
      const url = new URL(location.href); url.searchParams.delete("t");
      history.replaceState(history.state, "", url.pathname + url.search + url.hash);
    }
    return given || sessionStorage.getItem("pr-watch-token");
  } catch (e) { return given; }                         // storage off: the address keeps it
})();
const Q = "?t=" + encodeURIComponent(TOKEN);
const LIMIT = 30e3;                                     // a request that does not answer in 30 s failed (api.failed says so)
const limit = () => ({signal: AbortSignal.timeout(LIMIT)});
const api = {
  url(path, params = {}) {                              // "/api/health", {fresh: 1}: "/api/health?t=…&fresh=1"
    return path + Q + Object.entries(params).map(([key, value]) => `&${key}=${encodeURIComponent(value)}`).join("");
  },
  async get(path, params) {                             // the answer's JSON
    return (await fetch(api.url(path, params), {cache: "no-store", ...limit()})).json();
  },
  async html(path) {                                    // a card as htmx asks for it: the answer's HTML, a 404's card too
    return (await fetch(api.url(path), {headers: {"HX-Request": "true"}, cache: "no-store", ...limit()})).text();
  },
  async post(path, body) {                              // the answer's JSON; a 2xx with no JSON: {ok: true}; any other with none: {ok: false, message: "HTTP <status>"}; a body cut off: thrown
    const answer = await fetch(api.url(path), {method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(body || {}), ...limit()});
    try { return await answer.json(); } catch (e) {
      if (!(e instanceof SyntaxError)) throw e;          // a timeout or a broken connection while the body came: api.failed sorts it
      return answer.ok ? {ok: true} : {ok: false, message: "HTTP " + answer.status};
    }
  },
  failed(failure, answered, what) {                     // a press that threw, by where: {lost, words}
    // answered: thrown after the answer came (render, toast), the page's own; else no answer came and it may have worked
    if (answered) return {lost: false, words: `${what}: ${failure && failure.message || String(failure)}`};
    const late = failure && failure.name === "TimeoutError";   // AbortSignal.timeout's, past LIMIT; any other: a broken connection
    return {lost: true, words: `PR Watch did not answer${late ? ` in ${LIMIT / 1e3} s` : ""}. It may have done it: the card shows.`};
  },
  async form(path, fields) {                            // a form post, as Settings' pages send it: the answer's HTML, "" when refused
    const body = new URLSearchParams(fields).toString();
    const answer = await fetch(api.url(path), {method: "POST", headers: {"Content-Type": "application/x-www-form-urlencoded"}, body, ...limit()});
    return answer.ok ? answer.text() : "";
  },
  listen(heard, opened) {                              // GET /api/stream: {start, stop}
    let source = null, again = 0;
    const start = () => {
      if (source) return;
      const own = source = new EventSource(api.url("/api/stream"));
      own.onopen = opened;
      own.onmessage = m => heard(JSON.parse(m.data));
      own.onerror = () => own.readyState === 2 && source === own && (source = null, again = setTimeout(start, 3000));
    };
    start();
    return {start, stop: () => { clearTimeout(again); if (source) source.close(); source = null; }};   // stopped: no retry
  },
};
function post(path, body) { return api.post(path, body); }   // the page's older code calls it by this name
