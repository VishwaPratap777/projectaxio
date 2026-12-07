<div align="center">
  <img src="website/mark.svg" alt="Axiom" width="72">
  <p><strong>Axiom.</strong> Less context. Better code.</p>
</div>

<div align="center">

[![Axiom CLI version 0.1.0](https://img.shields.io/badge/Axiom_CLI-0.1.0-4059a0)](Cargo.toml)
[![Minimum Rust version 1.89](https://img.shields.io/badge/Rust-1.89%2B-dea584?logo=rust)](Cargo.toml)
[![Rust CI status](https://github.com/shashwatraajsingh/Axiom/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/shashwatraajsingh/Axiom/actions/workflows/ci.yml)
[![Agent integrations: Codex and Claude Code](https://img.shields.io/badge/Agents-Codex_%26_Claude_Code-515a71)](#get-started)

</div>

# Axiom

Axiom gives Codex and Claude Code a local workflow for shipping verifiable changes. It keeps source context focused, records what a change must prove, and ties completion to checks and review evidence for the current worktree.

[Get started](#get-started) · [From task to delivery](#from-task-to-delivery) · [Benchmarks](#benchmarks) · [Command map](#command-map) · [Roadmap](plan.md)

## Get started

Build the CLI from a checkout with Git and a Rust toolchain. The manifest declares Rust 1.89 as its minimum.

```sh
git clone https://github.com/shashwatraajsingh/Axiom.git
cd Axiom
cargo install --locked --path .
```

In the Git repository where you want to work, make sure there is an initial commit and `axiom` is on your `PATH`. Then set up the project and install the skills.

```sh
axiom init
axiom install both
```

Start a fresh session in that repository. Use **`$axiom` in Codex** or **`/axiom` in Claude Code**, then describe the change. For a single host, use `axiom install codex` or `axiom install claude`. Both hosts share the Rust CLI and task state under `.devflow/`.

### Project website

A standalone project website preview lives in [`website/`](website/). Preview it from the repository root with `python -m http.server 8000`, then open [http://localhost:8000/website/](http://localhost:8000/website/). It is a static introduction and product story; download links will be added when distribution is ready. Mango Grotesque is bundled with its license; Inter and desktop smooth scrolling load from external CDNs, with system-font and browser-scroll fallbacks.

The site source and its feature-aligned change history are in [website/](website/) and [CHANGELOG.md](CHANGELOG.md).

## From task to delivery

| Mode | What happens |
| --- | --- |
| **Fast** | A routine fix starts with an observable requirement and a root cause backed by a source or test reference. |
| **Standard** | A feature adds an implementation plan and maps its acceptance criteria to checks. |
| **Deep** | Detected high-risk work adds human approval tied to the task digest and explicit scope. Applicable risk gates can require security, API compatibility, migration, or rollback checks. |

The coding agent edits the files. Axiom uses the task summary and declared paths to choose a mode, budgets the context it retrieves, and checks the resulting diff against the recorded scope. All three implementation modes use the same delivery gate.

### Walk through a small change

Suppose the README needs to show the project initialization command. In `.devflow/config.toml`, replace the initial `checks = []` with a functionality check that can verify the exact requirement.

```toml
[[checks]]
name = "init example"
category = "functionality"
argv = ["grep", "-Fx", "axiom init", "README.md"]
```

Open a task. Copy the returned task ID into `task` before running the remaining commands.

```sh
axiom build "Document project initialization" --path README.md \
  --criterion "The README shows axiom init on its own line" \
  --plan "Add the command to the quick start and check the exact line"
```

```sh
axiom specify "$task" --criterion-check "1=init example"
axiom context "initialization" --task "$task"
```

After editing, run `axiom review "$task"` to get the required aspects and the review snapshot. Record each aspect in a TOML report under `.devflow/` or outside the worktree. A `checked` aspect needs evidence, `not_applicable` needs a task-specific reason, and `blocked` needs the concrete limitation. The functionality entry for this example looks like this.

```toml
[aspects.functionality]
outcome = "checked"
note = "The init example check matches the required command line"
evidence = [{ kind = "check", name = "init example" }]
```

Use `axiom guide review` for review instructions. Record defects with evidence, keep their original IDs when resolving them, and cite a regression check or explain why one is inapplicable. Each report needs an entry for every aspect listed by `axiom review`.

Once the report is ready, set `review_snapshot` to the snapshot from `axiom review`. Run `axiom verify "$task"` to obtain the configuration digest for pending or stale checks. Inspect the configured commands before setting `config_digest` to the reviewed value.

```sh
axiom review "$task" --record .devflow/review.toml --snapshot "$review_snapshot"
axiom verify "$task" --approve-config "$config_digest"
```

Run `axiom complete "$task"` when verification reports `delivery_ready: true`. Passing commands alone can leave acceptance criteria or review findings unresolved. If the task, configuration, worktree, or review changes, refresh the affected review and rerun verification. The reviewer judges whether evidence actually supports each conclusion.

For a Deep task, the human reviewer uses `axiom approve-risk "$task" "$task_digest"` after inspecting the plan and scope. The task digest, review snapshot, and check-configuration digest serve different purposes. Check execution follows the agent host's permissions.

## Benchmarks

Both benchmarks replayed prepared changes using **Axiom**, **Superpowers 7.0.2**, and **OpenSpec 2.3.0 Core**. Each tool received the same starting commit and expected source change for a case. The counts use `o200k_base` over selected instructions, normalized CLI output, and authored workflow documents. Runtime covers local workflow execution. Live model time, provider token usage, cost, and independent coding success were outside these runs.

### Three tiny fixes

The cases test an exact-capacity boundary, whitespace normalization, and an explicit zero retry delay. All three tools passed **36/36** replays. Axiom used **2,733–2,782** workflow-context tokens per case, **62.3–62.9% fewer** than Superpowers and **83.9–84.1% fewer** than OpenSpec. Superpowers had the shortest local median across the three cases.

![Three bug-fix cases with per-tool local median runtime, workflow-context tokens, and verified replay counts](assets/axiom-benchmark.webp)

[Replay script](benchmarks/tiny_fix.py) · [CI run and raw samples](https://github.com/shashwatraajsingh/Axiom/actions/runs/47323617582)

### A browser todo app

The app adds, completes, reopens, filters, and deletes tasks, with local browser storage. All three tools passed **6/6** Chromium replays with identical app files. Axiom used **2,719** workflow-context tokens, compared with **15,387** for Superpowers and **17,257** for OpenSpec. The respective local medians were **1.192 s**, **1.047 s**, and **2.724 s**.

![Todo app benchmark showing each tool’s local runtime, workflow-context tokens, commands, documents, and six passing runs](assets/todo-benchmark.webp)

To try the sample, serve it from this checkout with `python3 -m http.server 8000 --directory benchmarks/todo/app`. Open the local app at [localhost](http://localhost:8000).

[App source](benchmarks/todo/app/) · [Browser checks](benchmarks/todo/browser-check.cjs) · [Replay script](benchmarks/todo_feature.py) · [CI run and raw samples](https://github.com/shashwatraajsingh/Axiom/actions/runs/47518990117)

## Command map

Run `axiom --help` for the full list and `axiom <command> --help` for arguments.

| I want to… | Commands |
| --- | --- |
| Start a task | `axiom fix`, `axiom build`, `axiom plan` |
| Record requirements or export a spec | `axiom specify`, `axiom spec` |
| Find source | `axiom context`, `axiom symbol`, `axiom index --search` |
| Review, verify, and deliver | `axiom review`, `axiom verify`, `axiom approve-risk`, `axiom complete` |
| Save project knowledge or hand off work | `axiom remember`, `axiom memory`, `axiom checkpoint`, `axiom resume` |
| Inspect usage or troubleshoot setup | `axiom stats`, `axiom record-usage`, `axiom doctor`, `axiom guide` |

`axiom symbol` returns Rust, TypeScript, and TSX definitions with syntactic candidate call sites. For other languages, use text search. Memory notes cite committed project files and are flagged when their source changes. `axiom stats` distinguishes context estimates from any provider totals imported via `axiom record-usage`.

## Project status

Axiom implements the first workflow slice. Integration tests exercise both skill installation paths. End-to-end host compatibility and measured model usage are separate milestones. The live-agent benchmark directory describes the proposed evaluation and setup. When reporting a problem, include the agent host, the command, a minimal reproduction, and relevant verification output.

[Implementation plan](plan.md) · [Live-agent benchmark proposal](https://github.com/shashwatraajsingh/Axiom/blob/main/benchmarks/live/README.md) · [Report an issue](https://github.com/shashwatraajsingh/Axiom/issues)
