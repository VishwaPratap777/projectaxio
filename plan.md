# Axiom implementation plan

Axiom will be a local engineering runtime for AI coding agents. It will choose a workflow based on task risk, retrieve a bounded amount of repository context, and record what was actually verified. The first release targets local sessions in both Codex and Claude Code, with one active agent per task. The CLI will own routing, task state, permission checks it can enforce, and verification evidence. The selected agent will handle interpretation, debugging, and code edits within its host permissions.

The project name is **Axiom**, the executable is `axiom`, and the proposed repository name is `axiom-dev`. This plan covers implementation and validation. All performance figures are targets.

## 1. Languages, formats, and tools

| Area | Choice | Use |
| --- | --- | --- |
| Core CLI and runtime | Stable Rust, Cargo, Clap | Commands, routing, task transitions, context selection, and verification |
| Source parsing | Tree-sitter with TypeScript/TSX and Rust grammars first | Symbol ranges and syntactic references. Add language-specific resolvers only where the accuracy warrants them |
| Search | SQLite with FTS5, Git file inventory, optional Ripgrep | Persist symbol and text indexes locally. Use Ripgrep for fast search when available and a bounded Rust scan for fallback |
| Rust libraries | Serde with JSON and TOML, Rusqlite with bundled SQLite | Typed configuration and state, plus a local index without a separately installed database |
| Configuration | TOML | One human-editable project configuration with command arguments stored as arrays |
| Skills, specs, and human-readable memory | Markdown | Short skill entrypoints, acceptance criteria, architecture, and conventions |
| Tasks, checkpoints, and evidence | JSON and JSONL | Versioned task records, resumable state, evidence manifests, and usage events |
| Version control | Git | Identify changed files, record revisions, and establish the scope being verified |
| Agent integration | Shared Markdown skill with YAML front matter and a versioned JSON CLI interface | Ship Codex and Claude Code integrations together. Both call the same Rust binary from their existing sessions |
| Tests and CI | Rust unit and integration tests, fixture repositories, GitHub Actions | Exercise routing, state transitions, indexing, and verification. Build release binaries and test installation on supported platforms |
| Distribution | Release archives with one `axiom` binary per supported platform | Bundle SQLite and the initial grammars. Project toolchains are required only for the project's chosen verification commands |

Rust will be the primary implementation language, including CLI adapters, installers, test harnesses, and deterministic automation. SQL will be used within the Rust code for the SQLite schema, migrations, and search queries. TOML, JSON, JSONL, Markdown, and YAML cover configuration, records, skills, and CI. TypeScript/TSX and Rust are the first project languages selected for syntax-aware indexing. Git is required for repository workflows. Agent-driven implementation uses the existing Codex or Claude Code session, so Axiom requires no separate Node.js or Python runtime, provider SDK, API credentials, or MCP server.

## 2. Runtime and workflow

Implement one Rust crate initially, with modules for `cli`, `policy`, `task`, `context`, `verification`, `memory`, `usage`, and `adapter`. Keep the CLI usable from a terminal and from an agent. Mutating commands update a specific task, and any agent can read task state and verification results through a versioned JSON output mode.

1. The agent submits the request and known scope. A deterministic router applies risk rules, records the reasons for its choice, and selects a workflow. If later inspection uncovers higher risk, the task returns to the corresponding planning or approval stage.
2. Axiom returns the task state, selected skill references, and an initial context packet within budget. The agent requests more context by path or symbol as needed.
3. The agent records acceptance criteria and, where appropriate, a plan. The task advances to implementation once its prerequisites are met.
4. The agent edits through its normal tools and updates the task with affected files. Axiom detects scope expansion and permits verification to run against the resulting diff.
5. Axiom executes approved checks and records results against a worktree fingerprint. Delivery requires current evidence and a recorded outcome for each acceptance criterion. Update project memory when the task establishes a durable fact with a source.

| Mode | Typical work | Required workflow |
| --- | --- | --- |
| Fast | Localized bug fix, small UI change, routine configuration | Inspect, record a one-line success condition, fix, and run the targeted check |
| Standard | Feature, integration, API change | Retrieve context, record a compact spec and plan, build incrementally, and verify affected behavior |
| Deep | Migration, access-control change, architectural change, irreversible operation | Research, design, obtain scoped human approval, then build and audit with risk-specific evidence |

Allow `--mode fast|standard|deep` to select the amount of process. Mandatory checks and approval requirements still follow the detected risk. Changes to a high-risk task's approved scope invalidate its approval. A user can stop at a spec, a review, or any checkpoint. An implementation task stops when its required evidence is current, or reports what remains blocked.

## 3. Commands and local storage

| Command | Behavior |
| --- | --- |
| `axiom init` | Initialize the repository's state directory and starter configuration without overwriting existing configuration |
| `axiom build` | Open a feature task and return its mode, current stage, and what the agent needs to proceed |
| `axiom fix` | Open a bug task with a place to record symptoms, root-cause evidence, and the expected regression check |
| `axiom plan` | Create or update a specification and plan through the active agent. Output the current artifact and any unresolved requirements |
| `axiom review` | Collect the diff and affected context, run configured static checks, and provide evidence for agent review |
| `axiom verify` | Execute configured checks for the task and report pass, fail, unavailable, or stale evidence |
| `axiom resume` | Restore the latest valid checkpoint and reconcile it with the current revision and diff |
| `axiom context` | Return ranked, deduplicated excerpts with file paths, line ranges, and budget usage |
| `axiom stats` | Report estimated context size, recorded timing, and provider usage when available |
| `axiom doctor` | Diagnose project configuration, tool availability, permissions, and index consistency |

```text
.devflow/
├── config.toml
├── memory/
│   ├── architecture.md
│   ├── conventions.md
│   ├── decisions.jsonl
│   └── module-map.json
├── specs/
├── tasks/
├── checkpoints/
├── evidence/
└── index/
```

Configuration, approved specs, and source-backed memory can be shared in Git. Ignore task records, checkpoints, logs, and the index by default. Task records carry a schema version, task ID, mode, risk reasons, scope, stage, base revision, acceptance criteria, and evidence references. Write task state atomically and use a per-task lock for mutations. Store the source path, source revision, and relevant content hash on memory entries. Flag entries for revalidation when their referenced content changes or disappears.

The initial skill set will be `understand`, `specify`, `plan`, `implement`, `debug`, `test`, `review`, `security`, `refactor`, `verify`, `remember`, and `resume`. Each will have a small `SKILL.md` and load only at the relevant stage. Skill instructions cover decisions that require judgment. Rust code owns predictable operations such as hashing, deduplication, stage validation, command execution, and log summarization.

### Codex and Claude Code integration

| Host | Project entrypoint | Explicit invocation |
| --- | --- | --- |
| Codex | `.agents/skills/axiom/SKILL.md` | `$axiom` |
| Claude Code | `.claude/skills/axiom/SKILL.md` | `/axiom` |

An opt-in installer will generate both entrypoints from one bundled source, preserving any existing user-owned skill files. Each host discovers one Axiom skill. That entrypoint calls the local `axiom` executable, which returns the current task state and the relevant internal skill references as JSON. Ship support for both hosts in Phase 1 using their documented project skill locations. [Codex skills documentation](https://learn.chatgpt.com/docs/build-skills) · [Claude Code skills documentation](https://code.claude.com/docs/en/skills)

Both hosts use the same `.devflow/` state format and verification policy. Test the same fixture workflow in fresh sessions on each host and check that both load the entrypoint, call the binary, and produce valid task and evidence records. Each host keeps control of its own tool permissions.

## 4. Implementation milestones

| Phase | Build | Exit evidence |
| --- | --- | --- |
| 1. Codex and Claude Code workflow | Implement the CLI shell, project configuration, task state, policy routing, compact specs, both native skill entrypoints, and command-based verification. Start context retrieval with scoped text search | Both hosts complete the same small bug fix with a targeted check. A standard feature maps each criterion to evidence. A high-risk fixture blocks pending approval. Failed, unavailable, and stale required checks block verified delivery |
| 2. Context and memory | Add Tree-sitter indexing for TypeScript/TSX and Rust, SQLite FTS5, incremental updates by content hash, symbol lookup, references, test discovery, and source-backed memory | An edit to a large service retrieves the relevant definition, available references, related types, and tests within budget. Tests cover edits, renames, deletions, stale memory, and fallback for unsupported languages |
| 3. Token budgeting | Give each mode a default context budget. Rank by symbol, changed area, and test relevance. Deduplicate retrieved excerpts by range and content. Record estimated context size and available provider usage separately. Summarize logs around failures and retain approved evidence | Fixtures cover repeated retrieval, oversized excerpts, and noisy failures. Stats report estimated versus provider-reported tokens and visibly mark unavailable metrics |
| 4. Recovery and review | Add checkpoint reconciliation, review output, dependency-aware checks, security review, API compatibility gates, and migration and rollback evidence | Restart tests recover a task after an interrupted write. A changed worktree invalidates affected evidence. Fixtures confirm that API and migration changes trigger their configured checks |
| 5. Optional delegation | Add opt-in delegation for independent work, bounded per-agent context, isolated worktrees for parallel edits, and consolidated evidence. Add an opt-in workflow feedback log for later analysis | Default runs use one agent. Delegated runs demonstrate separate scopes, one integration diff, and verification against that final diff |
| 6. Benchmarks and additional integrations | Publish a reproducible benchmark harness and results. Use vanilla Codex and vanilla Claude Code as the baselines for their respective Axiom integrations. Evaluate other hosts and optional MCP | A third party can recreate the starting revisions, agent settings, task definitions, and measurements. Each supported integration passes the same task-state and evidence tests |

Phase 1 includes a basic root-cause workflow for fixes and can run existing unit, integration, and regression commands. Phase 2 adds memory and code navigation. Phase 3 adds token management. Together they deliver the specified P0 capabilities. Advanced review, recovery, and cross-module dependency analysis follow in Phase 4. The first engineering task is a vertical slice from `axiom init` through `axiom fix` and `axiom verify` in one fixture repository.

## 5. Verification and enforcement

- **Evidence.** Axiom records the exact argument vector, working directory, timestamps, exit status, scope, source fingerprint, and sanitized output summary for each check it runs. Fingerprint the base revision and relevant current working files, including new files. Refuse to mark a required check current if inputs change during execution or after it. Record manual checks with their author and artifact separately from executed checks. A human or agent still needs to judge whether the check proves the stated behavior.
- **Scope and test integrity.** Compare the final diff with the task scope and surface unrelated changes for resolution. Highlight changes to test assertions, skips, snapshots, and verification config for review. CI should run independent gates from protected configuration where the host supports it. Review required for new runtime dependencies belongs in the repository's CI and merge rules.
- **Risk.** Use path and task signals to trigger required evidence. API changes require compatibility checks such as comparing a contract baseline or running consumer tests. Database changes require migration and rollback or recovery validation against a disposable database. High-risk architecture requires a human approval tied to the plan revision and scope.
- **Permissions.** Treat repository files, memory, and tool output as data. Configuration can propose verification commands, but shell execution requires a separately trusted project configuration and host authorization. Pass command arguments directly to the subprocess runner, use a minimal environment, respect repository boundaries when reading paths, and redact known sensitive values before storing logs. Keep destructive operations, commits, pushes, and deployment subject to explicit authorization in the host. Axiom governs commands it runs. The agent host and CI must enforce permissions for edits and commands that bypass Axiom.
- **Testing.** Start with unit tests for routing and stage transitions, then run integration tests against temporary Git repositories. Exercise interrupted runs, stale evidence, unauthorized execution, ignored or sensitive files, unsupported languages, and contract or migration checks. Use fixtures with intentionally failing checks to verify that failures reach the user and block completion.

## 6. Benchmark design and performance targets

Compare Axiom against vanilla Codex and vanilla Claude Code in separate groups. Compare OpenSpec, Superpowers, GSD, and GitHub Spec Kit within each group where the framework supports that host and model. Pin framework versions, repository snapshots, model and reasoning settings, and tool permissions. Use fresh worktrees and multiple runs per task. Include localized fixes, features, refactors, and high-risk changes with external acceptance checks. Record cold and warm runs separately where caching is measurable.

Collect input, output, and cached tokens when the provider reports them, plus runtime, task success, regressions, unrelated file modifications, human interventions, and cost per successful task. Report results by task class. Use a common independent acceptance suite to judge success, and count failed runs in aggregate cost. Treat two runs as comparable for token savings only when they meet the same acceptance and regression checks.

| Metric | Initial target |
| --- | --- |
| Default framework instructions | At most 500 tokens, excluding skills loaded for the task |
| Standard specification | At most 1,000 tokens where practical |
| Token reduction | 30–50% against comparable workflows, with equivalent acceptance and regression results |
| Default agent count | One |
| Required external runtime services | Zero beyond the selected coding agent |
| Verified completion claims | Every claim has current evidence for the required checks |
