// ---------- chattext: a chat message's text as HTML: **bold**, `code`, [links](https://…), lists, quotes ----------
// The text is escaped first (the page's esc), so nothing a session or you wrote runs; only http(s) links are links.
// A line of "- " or "* " is a bullet, of "1. " a numbered item, of "> " a quote; the rest is paragraphs, a single
// line break kept. The session's say and ask and your own messages draw through it (ui/chat/).
const chatText = (() => {
  const inline = text => esc(text).replace(/`([^`]+)`/g, "<code>$1</code>").replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" target="_blank" rel="noopener">$1</a>');
  const KINDS = [[/^[-*] +(.*)/, "ul"], [/^\d+[.)] +(.*)/, "ol"], [/^> ?(.*)/, "blockquote"]];
  const kindOf = line => { for (const [pattern, tag] of KINDS) { const found = line.match(pattern); if (found) return [tag, found[1]]; } return ["p", line]; };
  function html(text) {                                 // blocks of one kind in a row become one list, quote or paragraph
    const blocks = [];
    for (const line of String(text || "").split("\n")) {
      if (!line.trim()) { blocks.push(null); continue; }
      const [tag, body] = kindOf(line), last = blocks[blocks.length - 1];
      if (last && last.tag === tag) last.lines.push(body); else blocks.push({tag, lines: [body]});
    }
    return blocks.filter(Boolean).map(({tag, lines}) => tag === "ul" || tag === "ol"
      ? `<${tag}>${lines.map(line => `<li>${inline(line)}</li>`).join("")}</${tag}>`
      : `<${tag}>${lines.map(inline).join("<br>")}</${tag}>`).join("");
  }
  return {html};
})();
