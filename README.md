![Axiom — Less context. Better code.](assets/axiom-banner.webp)

Axiom is a local engineering framework for Codex and Claude Code. It adapts the workflow to each task, pulls in relevant code, and records what was verified.

This repository contains the first workflow slice. See [the implementation plan](plan.md) for later milestones.

## Try the current workflow

Build with Rust and install the binary on your PATH using `cargo install --path .`. In a Git project with an initial commit, run:

```sh
axiom init
axiom install both
```

Start a fresh Codex or Claude Code session in that project. Invoke `$axiom` in Codex or `/axiom` in Claude Code and describe the task. Each uses the same binary and task files.

You can also run the CLI directly:

```sh
axiom fix "Correct the documentation" --path README.md
axiom specify <task-id> --criterion "README gives the correct command" --root-cause "The example was out of date"
axiom context "example"
axiom resume <task-id>
```

Configure checks in `.devflow/config.toml`. For example:

```toml
[[checks]]
name = "diff check"
argv = ["git", "diff", "--check"]
```

Map the first acceptance criterion to a check with `axiom specify <task-id> --criterion-check "1=diff check"` when that check actually proves the criterion. The CLI reports check results and mapped acceptance separately.

Once edits are ready, run `axiom verify <task-id>` to inspect the expected configuration digest. Review the configuration before supplying its digest to `axiom verify <task-id> --approve-config <digest>`. The digest ties the request to the command list you reviewed. Each check inherits the agent host's execution permissions. Axiom records observed exit status and timing and suppresses subprocess output in this version. Check results become stale when the task, configuration, or worktree fingerprint changes.

High-risk tasks stop at human review. The reviewer can authorize the exact task and scope with `axiom approve-risk <task-id> <task-digest>`, using the digest shown in task output. Keep this command behind a human approval boundary in your agent host. The CLI binds the receipt to the reviewed content. API, migration, rollback, and security gates use check categories in the TOML configuration. Provider totals can be imported manually. The two skill installation paths are covered by the CLI integration tests. Live-host behavior must also pass the Phase 1 compatibility check.

## Source context and project memory

Use `axiom context <query> --task <id>` for a compact text packet with a budget selected from the task mode. Use `axiom symbol <name>` for Rust, TypeScript, or TSX definitions and candidate calls. The calls are matched by syntax and spelling. Use `axiom index --search <phrase>` to find files in other languages through SQLite full-text search.

Save durable findings with `axiom remember <topic> <note> <source>`. The source must match a committed file. `axiom memory <query>` marks notes stale when their source content changes. `axiom stats <id>` shows retrieval sizes and rough token estimates. Use `axiom record-usage` for totals reported by the selected agent when available.

## Handoff and delivery

Run `axiom checkpoint <id> <label>` before handing off a longer task. `axiom resume <id> --checkpoint <label>` compares the checkpoint with the current revision and task. Export the current Markdown specification with `axiom spec <id>`.

Run `axiom complete <id>` after every acceptance criterion has a current passing check. Use `axiom guide <stage>` to retrieve one stage's guidance on demand.
