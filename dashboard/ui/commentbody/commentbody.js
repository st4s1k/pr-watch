// ---------- commentbody: a Jira comment's body, drawn from Jira's own format (ADF) ----------
// A document of nodes becomes preact nodes, never markup: text and its marks (bold, italic, code, strike, underline,
// link), paragraphs, headings, lists, tables, code blocks, quotes, panels, rules, breaks, mentions, emoji and inline
// cards. A link opens in a new tab, only for an http(s) or mailto address (any other shows as text). A node it does not
// know shows its children, else its text. A plain-text body (a str) is one paragraph that keeps its line breaks.
// Used by the comment (ui/jiracomment/).
const commentBody = (() => {
  const {h} = htmPreact;
  const safe = href => /^(https?:|mailto:)/i.test(href || "");
  const link = (href, inside) => safe(href) ? h("a", {href, target: "_blank", rel: "noopener"}, inside) : inside;
  const attrs = node => node.attrs || {};
  const kids = node => (node.content || []).map(adf);
  const tag = name => node => h(name, null, kids(node));
  const MARKS = {strong: "b", em: "i", code: "code", strike: "s", underline: "u"};
  const marked = node => (node.marks || []).reduce((inside, mark) => MARKS[mark.type] ? h(MARKS[mark.type], null, inside)
    : mark.type === "link" ? link(attrs(mark).href, inside) : inside, node.text || "");
  const BUILD = {
    doc: kids, paragraph: tag("p"), heading: tag("h4"), bulletList: tag("ul"), orderedList: tag("ol"), listItem: tag("li"),
    blockquote: tag("blockquote"), tableRow: tag("tr"), tableHeader: tag("th"), tableCell: tag("td"),
    codeBlock: node => h("pre", null, h("code", null, (node.content || []).map(one => one.text || "").join(""))),
    panel: node => h("div", {class: "cmpanel"}, kids(node)),
    table: node => h("table", null, h("tbody", null, kids(node))),
    rule: () => h("hr"), hardBreak: () => h("br"),
    mention: node => h("span", {class: "mention"}, attrs(node).text),
    emoji: node => attrs(node).text || attrs(node).shortName,
    inlineCard: node => link(attrs(node).url, attrs(node).url),
    text: marked,
  };
  const adf = node => node && typeof node === "object"
    ? (BUILD[node.type] || (other => other.content ? kids(other) : other.text || null))(node) : null;
  const of = body => typeof body === "string" ? h("p", {class: "cmplain"}, body) : adf(body);
  return {of};
})();
