# iOS debugging

Gather evidence before changing code. Discover the real targets, schemes, packages and tests; do not guess paths or build settings.

## Crashes
- Get the full crash report (Xcode Organizer, device logs via Console.app, or `.ips` files). Note exception type, termination reason and the crashed thread.
- Symbolicate with the matching dSYM: confirm the build UUID with `dwarfdump --uuid`, then use Xcode or `atos -o <binary> -l <load address> <addresses>`.
- Read `EXC_BAD_ACCESS` as a memory or lifetime problem, `EXC_BREAKPOINT`/`SIGTRAP` as a Swift runtime trap (force unwrap, out-of-range index, `fatalError`, precondition), and watchdog terminations (`0x8badf00d`) as main-thread blocking.
- Reproduce with Address Sanitizer, Thread Sanitizer or Zombie Objects enabled when memory or threading is suspected.

## Build errors
- Find the first error in the full build log; later errors are often cascades.
- Distinguish compiler, linker, code-signing and package-resolution failures. Check the scheme, configuration, target membership and deployment target involved.
- Reproduce from the command line with `xcodebuild -scheme <scheme> -destination <destination> build` to rule out local Xcode state. Clear derived data only as a deliberate step, and say so.

## UI state issues
- SwiftUI: identify the source of truth for the wrong value and how it flows (`@State`, `@Binding`, `@Observable`/`ObservableObject`, environment). Check view identity (`id`, `ForEach` identifiers) when state resets or animates unexpectedly.
- UIKit: check lifecycle timing (`viewDidLoad` vs `viewWillAppear`), cell reuse, and whether updates happen on the main thread.
- Use the view hierarchy debugger and temporary logging to confirm assumptions; remove debug code afterwards.

## Concurrency
- Look for UI updates off the main actor, data races flagged by Thread Sanitizer or strict concurrency warnings, and blocking work on the main thread.
- Check task lifetimes: unstructured `Task {}` outliving its owner, missing cancellation checks, and reentrancy across `await` points in actors.

## Simulator vs device
- Confirm where the issue occurs. Device-only issues often involve permissions, entitlements, code signing, background modes, performance or hardware; simulator-only issues may involve architecture or missing capabilities.
- Record OS version, device model and build configuration for every reproduction.

Report the evidence, the most likely cause, how it was confirmed and the minimal fix options.
