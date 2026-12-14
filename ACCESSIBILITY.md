# Accessibility

PR Watch aims to work well with keyboards, assistive tools, and varied display settings.

## What we support today

- **Keyboard navigation.** Common actions have keyboard shortcuts so you can work without a pointer.
- **Assistive labels.** Controls expose AccessKit widget labels and roles, verified in tests with `egui_kittest`.
- **Colour contrast.** Automated tests in `crates/window/tests/sheets/guard.rs` check WCAG contrast ratios across all 14 themes.

## Reporting an accessibility barrier

If a screen, control, or theme is hard to read or use, open an issue on `st4s1k/pr-watch`.
Tell us your operating system, theme, and assistive tool, and describe what blocked you.
