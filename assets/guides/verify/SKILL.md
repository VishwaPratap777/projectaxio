# verify

Inspect the check configuration and use the human-reviewed approval digest. Keep existing checks intact and add targeted regression checks when appropriate. Run verification after recording the current review or correcting any finding. Compare the observed results with the acceptance mappings and resolve failed checks within scope. Report unavailable checks, incomplete evidence, and unresolved findings explicitly.

Run `axiom complete <id>` only when `axiom verify <id>` shows `delivery_ready: true`. Axiom requires a current review, all applicable gates, closed findings, and current check evidence for the reviewed snapshot.
