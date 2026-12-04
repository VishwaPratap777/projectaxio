![Axiom — Less context. Better code.](assets/axiom-banner.webp)

Axiom is a local engineering framework for Codex and Claude Code. It adapts the workflow to each task, pulls in relevant code, and records what was verified.

This repository contains the first workflow slice. See [the implementation plan](plan.md) for later milestones.

## Tiny-fix benchmark

Both workflows changed one comparison from `<` to `<=` so a customer can reserve exactly the number of seats available. They started from the same Git commit, changed the same line, and passed the same regression after it failed on the original code.

![Tiny-fix benchmark comparing Axiom Fast at 2,710 context tokens and 222.5 ms with OpenSpec Core at 17,204 context tokens and 2,145.1 ms](assets/axiom-benchmark.webp)

| Workflow or measurement | Axiom Fast | OpenSpec 2.3.0 Core |
| --- | ---: | ---: |
| Path replayed | Diagnose → fix → review → verify → complete | Propose → apply → validate → archive |
| Selected skill and guide tokens | 913 | 10,849 |
| Recorded CLI output tokens | 1,362 | 6,141 |
| Task document tokens | 435 | 214 |
| **Total measured workflow-context tokens** | **2,710** | **17,204** |
| **Median local runtime (10 runs each)** | **222.5 ms** | **2,145.1 ms** |
| Observed runtime range | 217.9–271.2 ms | 2,128.3–2,177.1 ms |
| Provider-reported input, output, and cache tokens | Unavailable | Unavailable |
| Code diff and regression | +1/−1, passed | +1/−1, passed |

Axiom used **84.2% fewer workflow-context tokens**, and OpenSpec took **9.6× as long** at the median in this local replay. The benchmark alternated execution order across 10 fresh runs per tool on the same Ubuntu runner with an Axiom debug build and the packaged OpenSpec CLI. Timing covers instruction loading through verified completion or archive, including the regression checks. It excludes setup, installation, and live model calls.

The `o200k_base` counts cover selected instructions, normalized CLI output, and each authored task document once. Token counts matched across runs. Provider-reported tokens, model response time, and session costs remain unmeasured. [Benchmark source](benchmarks/tiny_fix.py) · [Verified CI run](https://github.com/shashwatraajsingh/Axiom/actions/runs/47318964518) · [OpenSpec Core workflow](https://github.com/Fission-AI/OpenSpec/blob/v2.3.0/docs-lab/reference/cli.md#openspec-init)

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
axiom specify <task-id> --criterion "README gives the correct command" --root-cause "The example was out of date" --root-cause-source README.md:12
axiom context "example"
axiom resume <task-id>
```

Configure checks in `.devflow/config.toml`. For example:

```toml
[[checks]]
name = "documentation test"
category = "functionality"
argv = ["grep", "-Fx", "axiom init", "README.md"]
```

Map the first acceptance criterion to a check with `axiom specify <task-id> --criterion-check "1=documentation test"` when that check actually proves the criterion. The CLI reports check results and mapped acceptance separately. Projects with an existing task should keep its baseline commands intact and add a new functionality check when needed.

Once edits are ready, run `axiom verify <task-id>` to inspect the expected configuration digest. Review the configuration before supplying its digest to `axiom verify <task-id> --approve-config <digest>`. The digest ties the request to the command list you reviewed. Each check inherits the agent host's execution permissions. Axiom records observed exit status and timing and suppresses subprocess output in this version. Check results become stale when the task, configuration, or worktree fingerprint changes.

High-risk tasks stop at human review. The reviewer can authorize the exact task and scope with `axiom approve-risk <task-id> <task-digest>`, using the digest shown in task output. Keep this command behind a human approval boundary in your agent host. The CLI binds the receipt to the reviewed content. API, migration, rollback, and security gates use check categories in the TOML configuration. Provider totals can be imported manually. The two skill installation paths are covered by the CLI integration tests. Live-host behavior must also pass the Phase 1 compatibility check.

## Source context and project memory

Use `axiom context <query> --task <id>` for a compact text packet with a budget selected from the task mode. Use `axiom symbol <name>` for Rust, TypeScript, or TSX definitions and candidate calls. The calls are matched by syntax and spelling. Use `axiom index --search <phrase>` to find files in other languages through SQLite full-text search.

Save durable findings with `axiom remember <topic> <note> <source>`. The source must match a committed file. `axiom memory <query>` marks notes stale when their source content changes. `axiom stats <id>` shows retrieval sizes and rough token estimates. Use `axiom record-usage` for totals reported by the selected agent when available.

## Handoff and delivery

Run `axiom checkpoint <id> <label>` before handing off a longer task. `axiom resume <id> --checkpoint <label>` compares the checkpoint with the current revision and task. Export the current Markdown specification with `axiom spec <id>`.

## Mandatory quality review

Run `axiom review <id>` to get the aspect list and snapshot digest. Write a TOML report under `.devflow/` or outside the worktree. Record every listed aspect using `checked`, `not_applicable`, or `blocked`. For each checked aspect, cite evidence matching the observed conclusion. Functionality must cite a check configured with `category = "functionality"` that exercises the expected behavior. Keep the report below 256 KiB. Give a task-specific reason for an inapplicable aspect and a concrete limitation for a blocked one. Applicable risk gates, functionality, and test integrity when test or CI paths changed require a checked assessment.

```toml
[aspects.functionality]
outcome = "checked"
note = "The configured documentation test passed"
evidence = [{ kind = "check", name = "documentation test" }]

[aspects.concurrency]
outcome = "not_applicable"
note = "The patch only changes static README text"

[findings.install-example]
summary = "The example omits the required argument"
evidence = [{ kind = "source", location = "README.md:12" }]

[findings.install-example.resolution]
note = "Restored the argument and added a regression check"
evidence = [{ kind = "source", location = "README.md:12" }]
regression_check = "documentation test"
```

Use `kind = "documentation"` with a local `location = "path:line"` for inspected documentation. A resolution can use `no_regression_test_reason` with a concrete explanation when a regression test is inapplicable. Keep the original finding and its evidence in later reports. Omit its resolution while the defect is open.

Record the report with `axiom review <id> --record <report.toml> --snapshot <digest>`. Then rerun `axiom verify <id> --approve-config <digest>` using the reviewed configuration digest. Axiom validates evidence references, check results, scope, and snapshot freshness. It relies on the reviewer to assess whether a source or check supports a claim and to identify all applicable aspects. Keep that review and configuration approval within your agent host’s trust boundary. Report external verification blockers explicitly.

Run `axiom complete <id>` when verification returns `delivery_ready: true`. Use `axiom install both` to upgrade the previous bundled entrypoints, and `axiom guide <stage>` to load details on demand.
