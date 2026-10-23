// ---------- parts: every component by name, with its states for the gallery (GET /gallery) ----------
// part(name, {draw(el, props), frame, states}): draw renders the component into el; frame is the class of the box it
// sits in on the page; states are named fixture props ("ok", "error", "long name", …), each one shown in the gallery.
const parts = {};
function part(name, spec) { parts[name] = spec; return spec; }
// later(name): a plugin's parts (pages.py's LATER), fetched the first time they show: GET /api/later once; a failed read is tried again. The page's api.
const loaded = {};
const later = name => loaded[name] || (loaded[name] = api.get("/api/later", {name}).then(({css, js}) => {
  if (!js) throw new Error("no part");
  const style = document.createElement("style"); style.textContent = css; document.head.append(style);
  const script = document.createElement("script"); script.textContent = js; document.head.append(script);
}).catch(failure => { delete loaded[name]; throw failure; }));
