// ---------- store: what the components show, one slice each ----------
// The page's read of the server (load) puts each component's slice here; a component re-renders only when its own
// slice changed (compared by value), at once, so a test that changes the page reads the new DOM in the same call.
const store = (() => {
  const slices = {}, kept = {}, listeners = {};
  const notify = key => (listeners[key] || []).forEach(listener => listener(slices[key]));
  return {
    get: key => slices[key],
    put(key, value) {                                   // true when the slice changed (its listeners ran)
      const text = JSON.stringify(value);
      if (key in kept && kept[key] === text) return false;
      kept[key] = text; slices[key] = value; notify(key);
      return true;
    },
    subscribe(key, listener) {                          // listener(slice) now (when there is one) and at every change
      (listeners[key] = listeners[key] || []).push(listener);
      if (key in slices) listener(slices[key]);
      return () => { listeners[key] = listeners[key].filter(other => other !== listener); };
    },
    redraw: notify,                                     // again with the same slice: a control the user changed goes back
  };
})();
