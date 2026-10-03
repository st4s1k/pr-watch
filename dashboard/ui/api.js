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
const api = {
  url(path, params = {}) {                              // "/api/health", {fresh: 1}: "/api/health?t=…&fresh=1"
    return path + Q + Object.entries(params).map(([key, value]) => `&${key}=${encodeURIComponent(value)}`).join("");
  },
  async get(path, params) {                             // the answer's JSON
    return (await fetch(api.url(path, params), {cache: "no-store"})).json();
  },
  async post(path, body) {                              // the answer's JSON; one that is not JSON: {ok: false, message}
    const answer = await fetch(api.url(path), {method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify(body || {})});
    try { return await answer.json(); } catch (e) { return {ok: false, message: "HTTP " + answer.status}; }
  },
};
function post(path, body) { return api.post(path, body); }   // the page's older code calls it by this name
