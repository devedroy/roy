---
name: maintain-roy-cli
description: Work safely on Roy's Rust CLI, registry, adapters, install/update behavior, and release pipeline.
---

# Maintain Roy CLI

Read `AGENTS.md` and `docs/DECISIONS.md`. Trace existing implementation first. For mutations, protect unmanaged files and local edits; make dry-run and idempotence testable. Preserve explicit tool selection during update/sync. Do not implement speculative adapter paths without verification. Run relevant Rust checks and report limitations.
