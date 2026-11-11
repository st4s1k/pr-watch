// ---------- Move to Quiet and Back to Your turn: a teammate's PR set aside by hand ----------
// The card says which one it offers (pr.quiet): "move" on a teammate's PR in Your turn, Ready or Author's turn (a link
// beside Review now), "back" on its Quiet row (an item of the ⋯ menu, drawn with no session). The page's act() posts it.
const quietMove = (() => {
  const key = pr => `${pr.repo}#${pr.number}`;
  const link = pr => pr.quiet === "move"
    ? `<button class="linkbtn" data-toquiet="${esc(key(pr))}" title="Set this PR aside. It stays in Quiet until you bring it back, or it is merged or closed.">Move to Quiet</button>` : "";
  const back = pr => pr.quiet === "back"
    ? `<button class="linkbtn" data-fromquiet="${esc(key(pr))}" title="Bring this PR back. Its news decide the band.">Back to Your turn</button>` : false;
  const press = (word, name) => button => {
    const [repo, pr] = button.dataset[name].split("#");
    return act(word, button.closest(".cardbar"), {repo, pr: Number(pr)});
  };
  return {link, back, buttons: {toquiet: press("quiet-move", "toquiet"), fromquiet: press("quiet-back", "fromquiet")}};
})();
