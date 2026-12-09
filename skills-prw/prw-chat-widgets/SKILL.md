---
name: prw-chat-widgets
description: 'Buttons in PR Watch''s chat, with ready widget lines. Use when you are in PR Watch''s chat and about to ask your user a question with a few fixed answers, such as yes or no, or to offer a draft to post or a short list to act on. Not for a plan, build or other work session.'
metadata:
  skill-docs-version: "13"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

A widget saves your user the typing. Post one in these three cases, in place of a text message. A question with open
answers stays `ticket-workflow chat <id> ask`, and plain news stays `ticket-workflow chat <id> say`.

## Post it

`ticket-workflow chat <id> widget '<line>'`, with `<id>` this chat's id. Take the ready line of your case and change its words. You
need no catalogue run for these three.

- Give each widget a `surfaceId` the chat does not have yet, such as `answer-2`. The chat refuses one it has.
- When your words hold an apostrophe, write the line to a file and run `ticket-workflow chat <id> widget --file <file>`.
- A line break inside a text is `\n`. The whole widget stays on one line.
- The window adds "Chat about this" or "Dismiss", so send no close button.
- A press comes back to you as one `action` line. Put each value you need in the event's `context`.
- The event's `userMessage` is what your user's bubble says for the press. Without it, the bubble says the button's
  text.
- Your user may type the answer instead. Act on that the same way.
- For any other widget, `ticket-workflow chat <id> widget --catalog` prints the components and how to use them.

## A question with 2 to 4 fixed answers

The question is the `Text`, and each answer is a `Button` of its own. Make the answer you recommend `primary` and the
others `borderless`.

```json
{"version":"1.0","createSurface":{"surfaceId":"answer","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json","components":[{"id":"root","component":"Column","children":["ask","buttons"]},{"id":"ask","component":"Text","text":"Shall I close both in Jira?"},{"id":"buttons","component":"Row","children":["yes","no"]},{"id":"yes-text","component":"Text","text":"Close both"},{"id":"yes","component":"Button","child":"yes-text","variant":"primary","action":{"event":{"name":"close-both","userMessage":"Close both"}}},{"id":"no-text","component":"Text","text":"Not now"},{"id":"no","component":"Button","child":"no-text","variant":"borderless","action":{"event":{"name":"not-now","userMessage":"Not now"}}}]}}
```

## A draft to post

Such as a PR comment or a Jira comment. Write the draft to a file first. The `Text` shows the same words, `target`
says where they go and `file` names the file.

```json
{"version":"1.0","createSurface":{"surfaceId":"draft","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json","components":[{"id":"root","component":"Card","child":"body"},{"id":"body","component":"Column","children":["words","post"]},{"id":"words","component":"Text","text":"The migration already adds both columns, so this story keeps them."},{"id":"post-text","component":"Text","text":"Post it"},{"id":"post","component":"Button","child":"post-text","variant":"primary","action":{"event":{"name":"post","userMessage":"Post it","context":{"target":"orders#12","file":"/path/to/comment.md"}}}}]}}
```

Post nothing before the press. On the press, post the file to the target, once.

## A short list of things to act on

One button for each thing, and one press acts on that thing. Say first what a press does, with
`ticket-workflow chat <id> say`. Put your own rows in `dataModel.items`; a press sends the row's `name` as `item`.

```json
{"version":"1.0","createSurface":{"surfaceId":"items","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json","components":[{"id":"root","component":"List","children":{"componentId":"pick","path":"/items"}},{"id":"pick","component":"Button","child":"label","action":{"event":{"name":"pick","context":{"item":{"@path":"name"}}}}},{"id":"label","component":"Text","text":{"@path":"name"}}],"dataModel":{"items":[{"name":"orders#12"},{"name":"billing#7"}]}}}
```
