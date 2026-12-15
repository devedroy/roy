# Android debugging

Gather evidence before changing code. Discover the real modules, call sites, tests and build configuration; do not guess paths. When asked for a plan, explain the evidence, reproduction and minimal fix options before editing.

## Crashes
- Read the full stack trace, including every `Caused by:` section; the deepest app frame is usually the best starting point.
- Map frames to source by searching the repository. For obfuscated release traces, retrace with the matching mapping file (`retrace` from the Android SDK command-line tools).
- Common signatures: `NullPointerException` from platform or Java interop, `IllegalStateException` from lifecycle or Fragment transactions after state save, `ClassNotFoundException`/`NoSuchMethodError` from shrinker rules or dependency conflicts.

## ANRs and performance
- Pull ANR traces (`/data/anr/` or `adb bugreport`) and inspect the main thread: look for blocking I/O, locks, binder calls or long synchronous work.
- Enable StrictMode in debug builds to surface disk and network access on the main thread.
- Use a profiler or system trace rather than guessing at hot paths.

## Build failures
- Rerun the failing task with `--stacktrace` (or `--info`) and find the first real error.
- Distinguish compilation, annotation processing/code generation, resource merging, manifest merging, dependency resolution and shrinking failures.
- Inspect dependency conflicts with `./gradlew :<module>:dependencies` or `dependencyInsight`. Clear caches only as a deliberate, stated step.

## Incorrect behavior and state
- Trace the wrong value from the UI back to its source of truth (ViewModel state, repository, database, network response).
- Check lifecycle timing: configuration changes, process death, back stack restoration and collectors running while the UI is stopped.
- Check threading: work on the wrong dispatcher, races between coroutines, and cancelled scopes dropping results.
- Compare behavior across build variants, flavors, OS versions and devices.

## Tools
- `adb logcat` filtered by PID or tag; `adb shell dumpsys activity` / `dumpsys package` for app state; `adb shell am start` for deep links.
- Debugger breakpoints and temporary logging to confirm assumptions; remove debug code afterwards.

Report the evidence, the most likely cause, how it was confirmed and the minimal fix options.
