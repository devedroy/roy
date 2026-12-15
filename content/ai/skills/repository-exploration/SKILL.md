# Repository exploration

Build an evidence-based understanding of a codebase without inventing paths or architecture. Do not change code during investigation-only tasks.

## Orient
- Read top-level documentation, contribution guides and decision records first.
- Identify languages, build system, module or package layout, and how the project is built and tested (build files, CI configuration, scripts).

## Find real entry points
- Search for the names, strings, routes, identifiers or error messages related to the question.
- Locate entry points: main functions, app or service startup, routing tables, dependency injection setup, CLI command definitions.
- Confirm a file or symbol exists before referring to it.

## Follow the flow
- Trace call paths from entry point to the behavior in question, reading definitions rather than inferring from names.
- Note where data is created, transformed, stored and returned.
- Check configuration, feature toggles and build variants that change behavior.

## Learn conventions
- Find existing examples of the kind of code being asked about and the tests that cover them.
- Note naming, error handling, layering and dependency patterns that new code should follow.
- Use version history (`git log`, `git blame`) to understand why non-obvious code exists.

## Report
- Answer with file paths and symbol names as evidence.
- Separate what was confirmed from what is inferred, and state remaining uncertainty.
- Point to the most relevant files for the next step.
