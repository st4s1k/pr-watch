// ---------- parts: every component by name, with its states for the gallery (GET /gallery) ----------
// part(name, {draw(el, props), frame, states}): draw renders the component into el; frame is the class of the box it
// sits in on the page; states are named fixture props ("ok", "error", "long name", …), each one shown in the gallery.
const parts = {};
function part(name, spec) { parts[name] = spec; return spec; }
