# Kotlin and Android engineering

Follow the project's existing conventions first; apply these where the project is silent.

## Null safety
- Model absence with nullable types; avoid `!!` in production code. Use `?.`, `?:`, `requireNotNull` with a message, or early returns.
- Validate platform/Java inputs (intents, bundles, JSON, nullable SDK returns) at the boundary.
- Do not use `lateinit` for values that can legitimately be missing.

## Coroutines and structured concurrency
- Launch from a lifecycle-owned scope (`viewModelScope`, `lifecycleScope`, an injected scope). Never use `GlobalScope`.
- Make suspend functions main-safe: switch dispatchers inside the function doing blocking work, and inject dispatchers so tests can replace them.
- Do not swallow `CancellationException`; rethrow it when catching broad exceptions.
- Prefer `Flow` for streams and `suspend` for one-shot results; collect UI flows with lifecycle awareness (`repeatOnLifecycle`, `collectAsStateWithLifecycle`).

## State and immutability
- Expose read-only state (`StateFlow`, `List`, `val`) and keep mutable holders private.
- Model UI state as immutable data classes; update with `copy` / `update {}`.
- Keep Activities, Fragments and composables free of business logic; never hold `Context`, `View` or `Activity` references in long-lived objects.
- Survive configuration changes and process death for user-entered state (ViewModel, `SavedStateHandle`).

## Resources
- No hardcoded user-visible strings, colors or dimensions in code; use resources and placeholders (`%1$s`) instead of string concatenation.
- Provide content descriptions for meaningful images and controls.

## Modules and Gradle
- Respect existing module boundaries and dependency direction; do not add dependencies that create cycles or reach into another module's internals.
- Prefer `internal` visibility for module-private code.
- Add dependencies through the project's existing mechanism (version catalog, convention plugins); do not hardcode versions in module build files when a catalog exists.

## Testing
- Add or update unit tests for changed logic; keep tests deterministic (test dispatchers, fakes, no real network or sleeps).
- Test behavior through public APIs, not private implementation details.
- Run the relevant module's tests and lint before reporting work as complete.
