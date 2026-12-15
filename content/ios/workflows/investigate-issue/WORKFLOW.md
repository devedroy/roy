# Investigate an iOS issue

Investigate the issue described by the user. Apply the `ios-debugging` skill if available. Do not edit code until the cause is supported by evidence, unless the user asked for a fix directly.

1. **Restate the issue.** Capture symptom, expected behavior, app version, build configuration, iOS version, device or simulator, and steps to reproduce. List what is unknown and ask only for details that block progress.
2. **Reproduce.**
   - Identify the scheme and destination; list simulators with `xcrun simctl list devices` if needed.
   - Build and run the reported steps on the reported environment; note whether the issue is consistent or intermittent, and whether it differs between simulator and device.
   - If it cannot be reproduced, record what was tried and continue from available evidence.
3. **Collect evidence.**
   - Capture console output for the app process (Xcode console, Console.app, or `xcrun simctl spawn booted log stream --predicate 'process == "<AppName>"'`).
   - For crashes, obtain and symbolicate the crash report; record the crashed thread and exception.
   - For hangs, capture a sample or Instruments trace; for build failures, record the first real error from the full build log.
4. **Locate the code.** Map symbolicated frames, view names, log messages or identifiers to real files and targets by searching the repository. Identify callers, recent changes (`git log -p` on suspect files) and existing tests.
5. **Form hypotheses.** List candidate causes ranked by how well they explain all observed evidence. Note what evidence would confirm or rule out each one.
6. **Verify.** Test the leading hypothesis with the cheapest decisive check: a failing unit test, a breakpoint, targeted logging, or a sanitizer run. Discard hypotheses the evidence contradicts.
7. **Propose a minimal fix.** Change the smallest surface that addresses the root cause, not just the symptom. Add or update a test that fails before and passes after. Call out effects on other targets, configurations or iOS versions.
8. **Validate.** Rerun the reproduction steps and relevant tests. Confirm the original symptom is gone.
9. **Report.**
   - Root cause, with the evidence (log excerpts, symbolicated frames, file references).
   - Fix or fix options with tradeoffs.
   - What was verified and what was not (devices, simulators, iOS versions, configurations).
   - Follow-up risks or open questions.
