![Axiom — Less context. Better code.](assets/axiom-banner.webp)

Axiom is a local engineering framework for Codex and Claude Code. It adapts the workflow to each task, pulls in relevant code, and records what was verified.

This repository contains the first workflow slice. See [the implementation plan](plan.md) for later milestones.

## Tiny-fix benchmark

We compared Axiom Fast, Superpowers 7.0.2, and OpenSpec 2.3.0 Core on three one-line fixes covering exact capacity, whitespace in display labels, and an explicit zero retry delay. Each tool started from the same commit for a given case and had to produce the exact expected source diff.

![Three-fix benchmark. Axiom used 2,733–2,782 workflow-context tokens and took 196–199 ms at the median. Superpowers used 7,364–7,383 tokens and took 109–115 ms. OpenSpec used 17,184–17,234 tokens and took 1,694–1,784 ms. All three passed 36 of 36 replays.](assets/axiom-benchmark.webp)

Axiom used **62.3–62.9% fewer workflow-context tokens than Superpowers**. Superpowers had the shortest median local runtime at **109–115 ms**, followed by Axiom at **196–199 ms** and OpenSpec at **1,694–1,784 ms**. Superpowers used **7 top-level commands** and created **no task documents** per replay. Axiom used **14 commands** and created **one review document**, while OpenSpec used **12 commands** and created **four task documents**. Each tool passed **36/36 replays**.

The benchmark balanced tool order across 12 fresh runs per tool and case on one Ubuntu runner. A prepared patch kept the code change identical across tools. Axiom ran its CLI completion gate, OpenSpec validated and archived its spec artifacts, and the Superpowers replay followed its bootstrap, systematic debugging, test-driven development, and verification instructions using Git and the regression tests. Timing covers instruction loading through verification or archive and excludes setup, installation, and model execution. Counts use `o200k_base` and include selected instructions, normalized CLI output, and each authored document once. Provider-reported usage and costs remain unmeasured. [Benchmark source](benchmarks/tiny_fix.py) · [Verified CI run and raw samples](https://github.com/shashwatraajsingh/Axiom/actions/runs/47323617582) · [Superpowers 7.0.2](https://github.com/obra/superpowers/tree/v7.0.2)

## Todo app benchmark

The [todo app](benchmarks/todo/app/) adds, completes, reopens, filters, and deletes tasks. It saves them in the browser and runs without runtime packages. To try it locally from this repository, run `python3 -m http.server 8000 --directory benchmarks/todo/app` and open `http://localhost:8000`.

![Todo app benchmark. Axiom Standard used 2,719 context tokens and took 1.192 seconds at the median. Superpowers used 15,387 tokens and took 1.047 seconds. OpenSpec used 17,257 tokens and took 2.724 seconds. Each passed all six runs.](assets/todo-benchmark.webp)

For this feature replay, Axiom used **82.3% fewer workflow-context tokens than Superpowers** and **84.2% fewer than OpenSpec**. Superpowers had the shortest median local runtime. All three workflows passed **6/6 replays** with identical application files. Chromium checked task actions, blank input, literal markup, mobile layout, keyboard focus, reload persistence, and recovery from invalid saved JSON.

Each run began at the same starter commit, reproduced the missing UI, and applied the same prepared implementation. Axiom ran its Standard workflow and completion gate. OpenSpec proposed, validated, and archived the feature. The Superpowers replay used selected planning, TDD, and verification skills. We measured local elapsed time and `o200k_base` workflow-context tokens. Setup, live model calls, interactive approvals, and delegated review were outside the replay. [Benchmark source](benchmarks/todo_feature.py) · [Browser tests](benchmarks/todo/browser-check.cjs) · [Verified CI run and raw samples](https://github.com/shashwatraajsingh/Axiom/actions/runs/47518990117)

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
