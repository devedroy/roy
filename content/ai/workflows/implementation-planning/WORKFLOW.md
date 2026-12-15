# Implementation planning

Produce a plan for the change described by the user. Do not edit files until the user approves the plan.

1. **Understand the request.** Restate the goal, the expected outcome and how success will be judged. Identify constraints (compatibility, performance, deadlines, platforms). Ask about anything ambiguous that would change the plan.
2. **Explore the code.** Apply the `repository-exploration` skill if available.
   - Find the real entry points, call paths, data models and configuration involved.
   - Identify existing patterns, utilities and tests to reuse.
   - Note relevant documentation, decision records and recent changes.
   - Cite file paths for every claim about the current behavior.
3. **List assumptions.** Separate verified facts from assumptions. For each assumption, say how it could be checked and what changes if it is wrong.
4. **Compare options.** Describe two or three viable approaches when they exist. For each, give scope, risk, effort and fit with existing conventions. Recommend one and explain why; prefer the simplest option that meets the goal.
5. **Write the step plan.** Number the steps in implementation order. For each step:
   - Files or modules to change or add.
   - What changes, at a level a reviewer can check.
   - How the step will be verified (test, build, manual check).
   Keep steps small enough to review independently.
6. **Identify risks.** Cover regressions, migrations or data changes, backward compatibility, security and privacy, and rollback. Note anything out of scope or deferred.
7. **Present and stop.** Share the plan with open questions at the top. Wait for approval or changes before implementing; update the plan if new evidence contradicts it.
