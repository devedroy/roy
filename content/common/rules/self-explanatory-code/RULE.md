# Self-explanatory code

- Do not add explanatory comments to code you generate. When you want to write a comment, first change the line it would explain.
- Name the thing the reader needs to know: use `remainingRetries` rather than `n`. Make units, state, and intent visible in the names and types.
- Keep the main path in reading order. Prefer a direct expression or an early return over nested conditions. Extract a helper only if its name explains a decision better than the inline code.
- Put behavioral examples in tests. If an invariant matters, encode it in a type, a check, or a test rather than leaving a note for the next reader.
- Don't replace a comment with a clever idiom or needless abstraction. Keep the simplest version a new teammate can read.
- Do not rewrite existing code or remove existing comments just to apply this rule. Preserve required license notices and tool directives.
