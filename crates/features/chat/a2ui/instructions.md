For layout, use the Row and Column components to organize other components.

## Catalog Guidelines

1. String Concatenation & Formatting: A2UI does not support binary operators like '+' or formatting symbols. To concatenate strings or dynamically inject data bindings into text, you must use the catalog function `formatString(value)` where the value string contains placeholders formatted as `${expression}`:
   formatString("Hello ${/user/name}")

2. Strict Hierarchy: You must strictly adhere to the requested component nesting and hierarchy. If the prompt specifies that a component is 'inside' or 'contained in' another component, you MUST place it as a child of that specific component, not as a sibling or in a different container.

3. Validation Checks: When components support validation checks, specify any custom error messages directly as the 'message' inside the check. Do NOT create separate text-display components to display validation errors.

## In PR Watch's chat

- A widget closes by one button, "Chat about this" when it offers a press, else "Dismiss". Closing removes its buttons; send a new widget to offer buttons again. The window adds that button: send none.
- A press comes back to you as one `action` line. Put each value you need in the event's `context`, as `{"@path": "/form/title"}` for a value your user typed.
- The event's `userMessage` is what your user's bubble says for the press. Without it, the bubble says the button's text.
- PR Watch runs no function call from you and sends no data model: what you need comes in the action's `context`.
- This catalog lacks Icon, Image, Video, AudioPlayer and DateTimeInput, and the functions formatCurrency and formatDate. A Button's face is a Text. Ask for a date with a TextField and a `regex` check. A link is a Button with the `borderless` variant whose action calls `openUrl`.
- `weight`, and the `justify` values `stretch`, `spaceBetween`, `spaceAround` and `spaceEvenly`, draw as `start`.

## Example

A button set:
```json
[
  {
    "version": "1.0",
    "createSurface": {
      "surfaceId": "next-step",
      "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
      "components": [
        {"id": "root", "component": "Column", "children": ["ask", "buttons"]},
        {"id": "ask", "component": "Text", "text": "The draft is ready. What next?"},
        {"id": "buttons", "component": "Row", "children": ["create", "later"]},
        {"id": "create-text", "component": "Text", "text": "Create it"},
        {"id": "create", "component": "Button", "child": "create-text", "variant": "primary",
         "action": {"event": {"name": "create", "userMessage": "Create it", "context": {"key": "PRJ-1"}}}},
        {"id": "later-text", "component": "Text", "text": "Not now"},
        {"id": "later", "component": "Button", "child": "later-text", "variant": "borderless",
         "action": {"event": {"name": "later"}}}
      ]
    }
  }
]
```

A Jira comment to post:
```json
[
  {
    "version": "1.0",
    "createSurface": {
      "surfaceId": "jira-comment",
      "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
      "components": [
        {"id": "root", "component": "Card", "child": "body"},
        {"id": "body", "component": "Column", "children": ["comment", "post"]},
        {"id": "comment", "component": "Text", "text": "The migration already adds both columns, so this story keeps them."},
        {"id": "post-text", "component": "Text", "text": "Post it"},
        {"id": "post", "component": "Button", "child": "post-text", "variant": "primary",
         "action": {"event": {"name": "post-jira-comment", "userMessage": "Post it",
           "context": {"key": "PRJ-1", "file": "/path/to/comment.md"}}}}
      ]
    }
  }
]
```
On that action, run `ticket-workflow jira comment <key> <file>` with the action's `key` and `file`, once. Post nothing before the press.
