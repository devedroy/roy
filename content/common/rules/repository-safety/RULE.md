# Repository safety

- Preserve the established architecture, conventions and code style; do not introduce new patterns when an existing one fits.
- Do not assume files, modules, commands or configuration exist; verify them first.
- Keep changes scoped to the task. Avoid unrelated refactors, renames and formatting changes.
- Never silently overwrite, move or delete files you did not create; confirm first and preserve user changes.
- Do not modify generated files, lock files, vendored code or build output by hand unless the task requires it.
- Keep secrets, credentials and personal data out of code, logs, commits and output.
- Prefer reversible changes. Ask before destructive operations such as history rewrites, force pushes, mass deletions or data migrations.
- Validate changes with the relevant build, tests and linters, and report anything that could not be validated.
