// ---------- a red Stale main links the PR's page (Update branch), its hover the status's words; never its run ----------
const staleMain = {link: pr => pr.staleMain && pr.staleMain.state === "red"
  ? {url: pr.url, title: pr.staleMain.text || "Stale main: update this branch"} : null};
