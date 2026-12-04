# review

Run `axiom review <id>` for the changed paths, required aspects, and snapshot digest. Cover each listed aspect in a TOML report. Use `checked` with source, local documentation, or execution references, `not_applicable` with a task-specific reason, and `blocked` with the specific missing verification. Cite a configured executable check for functionality. Use `axiom review <id> --record <report> --snapshot <digest>` to record it. The README documents the report format.

Support each technical conclusion with an observation you can trace to the cited source, check, or documentation. Record detected defects as findings and fix those within scope. Preserve each finding ID and original evidence, record the correction and its current evidence, and name the regression check or explain why one is inapplicable. Reassess the affected aspects on the new snapshot. Report unresolved findings and external blockers explicitly.
