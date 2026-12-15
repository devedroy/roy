# Swift engineering

Follow the project's existing conventions first; apply these where the project is silent.

## Optionals and errors
- Do not force unwrap (`!`), force cast (`as!`) or `try!` in production code. Use `guard let`, `if let`, `??`, or throw a meaningful error.
- Avoid implicitly unwrapped optionals except where a framework requires them (for example, outlets).
- Use `throws` or typed results for recoverable failures; reserve `fatalError`/`precondition` for programmer errors that must never ship.

## Types and immutability
- Prefer `let` over `var`, and structs and enums over classes unless reference semantics or identity are required.
- Model finite states with enums and associated values instead of flags or optionals that can conflict.
- Keep types small and focused; use protocols for seams that tests need, not by default.

## Concurrency
- Prefer async/await and structured concurrency (`async let`, task groups) over callbacks and unstructured `Task {}`.
- Annotate UI-facing types and APIs with `@MainActor`; never update UI from a background context.
- Protect shared mutable state with actors or confine it to one actor; make types crossing concurrency boundaries `Sendable`.
- Respect cancellation in long-running work, and do not block the main thread with synchronous I/O.
- Capture `self` weakly in escaping closures that may outlive their owner.

## Access control
- Use the narrowest access level that works: `private` by default, `internal` within a module, `public` only for deliberate API.
- Mark classes `final` unless designed for subclassing.

## Resources and UI
- No hardcoded user-visible strings; use the project's localization mechanism.
- Provide accessibility labels for meaningful images and controls, and support Dynamic Type.

## Testing
- Add or update tests for changed logic; keep them deterministic (inject clocks, network and storage; no sleeps).
- Test behavior through public interfaces; use async test functions for async code.
- Build and run the relevant test target before reporting work as complete.
