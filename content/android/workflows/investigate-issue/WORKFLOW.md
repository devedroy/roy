# Investigate an Android issue

Investigate the issue described by the user. Apply the `android-debugging` skill if available. Do not edit code until the cause is supported by evidence, unless the user asked for a fix directly.

1. **Restate the issue.** Capture symptom, expected behavior, affected build variant, OS version, device and steps to reproduce. List what is unknown and ask only for details that block progress.
2. **Reproduce.**
   - Check connected devices with `adb devices -l`.
   - Install the relevant build and run the reported steps; note whether the issue is consistent or intermittent.
   - If it cannot be reproduced, record what was tried and continue from available evidence.
3. **Collect evidence.**
   - Clear and capture logs: `adb logcat -c`, reproduce, then `adb logcat -d` (filter by the app's PID with `--pid=$(adb shell pidof -s <package>)`).
   - For crashes, extract the full stack trace including `Caused by:` chains; for ANRs, pull `/data/anr/` traces or a bug report (`adb bugreport`).
   - For build failures, rerun the failing Gradle task with `--stacktrace` and record the first real error.
4. **Locate the code.** Map stack frames, screen names, resource IDs or log tags to real files and modules by searching the repository. Identify callers, recent changes (`git log -p` on suspect files) and existing tests.
5. **Form hypotheses.** List candidate causes ranked by how well they explain all observed evidence. Note what evidence would confirm or rule out each one.
6. **Verify.** Test the leading hypothesis with the cheapest decisive check: a failing unit test, targeted logging, a debugger breakpoint, or a controlled repro. Discard hypotheses the evidence contradicts.
7. **Propose a minimal fix.** Change the smallest surface that addresses the root cause, not just the symptom. Add or update a test that fails before and passes after. Call out side effects on other variants, modules or OS versions.
8. **Validate.** Rerun the reproduction steps and relevant tests and lint. Confirm the original symptom is gone.
9. **Report.**
   - Root cause, with the evidence (log excerpts, stack frames, file references).
   - Fix or fix options with tradeoffs.
   - What was verified and what was not (devices, variants, OS versions).
   - Follow-up risks or open questions.
