# Proposed live benchmark (not executed against any provider)

Keep the historical replay under benchmarks/todo_feature.py untouched. This directory is an additive proposal. Use a dedicated disposable Linux Docker host, not a developer machine. The evaluator is outside the agent container. The agent image must contain only tools and framework skills, never the repository, judge, canonical solution or previous run. Do not publish the grader to a repository accessible from the agent during a scored run. No paid calls are made by plan mode, unit tests, or image build. Do not run live until separate explicit approval of exact config, run count and a genuine externally enforced spend ceiling. The config boolean is an acknowledgement, NOT a spend limiter. If no enforceable ceiling is available, do not execute. Container network must permit only approved provider endpoints; no GitHub, package registry, arbitrary web or external tools. The example leaves this unresolved deliberately.

## Freeze inputs

Use the same framework versions as the historical benchmark: OpenSpec 2.3.0 Core and Superpowers commit 22f0b463e7a5e579904dd6211a520321035526f7 (v7.0.2). Pin Axiom to the reviewed commit (record `git rev-parse HEAD`), Codex CLI to exact package version, model to an available immutable snapshot, reasoning effort, node and Playwright image digests, host hardware, network policy, date and rates. Playwright 1.56.1. Use a dedicated API project/key and no subscription auth. Disable delegation in this first single-agent track; verify with the selected Codex version, including the actual config key, before scored runs. Native workflow approval blockers must be recorded rather than fabricated. No hidden tests or solution patches supplied. No per-arm custom implementation hints. Frameworks are installed before timing; setup time recorded separately. All runs use fresh containers and workspaces; no shared writable home or session. The plain Codex control helps distinguish framework benefit from model skill. The undo fixture is the same committed app for every arm, not a previous generated submission.

## Build images (free local preparation; registry access required)

From Axiom repository root after copying this directory in, choose the exact reviewed revisions. Build the Axiom binary for Linux in a matching architecture and libc environment. Example commands:

```sh
cargo build --locked --release
mkdir -p /tmp/axiom-agent-context
cp target/release/axiom /tmp/axiom-agent-context/axiom
cp benchmarks/live/Dockerfile.agent /tmp/axiom-agent-context/Dockerfile
git clone https://github.com/obra/superpowers.git /tmp/axiom-superpowers
git -C /tmp/axiom-superpowers checkout --detach 22f0b463e7a5e579904dd6211a520321035526f7
cp -R /tmp/axiom-superpowers/skills /tmp/axiom-agent-context/superpowers-skills
docker build --build-arg NODE_IMAGE="$PINNED_NODE_IMAGE" --build-arg CODEX_VERSION="$PINNED_CODEX_VERSION" -t axiom-live-agent /tmp/axiom-agent-context
docker build -f benchmarks/live/Dockerfile.judge --build-arg PLAYWRIGHT_IMAGE="$PINNED_PLAYWRIGHT_1561_IMAGE" -t axiom-live-judge benchmarks/live
```

Record immutable image IDs and use digest-addressed image references in config (push to a private registry only if separately approved; alternatively use locally available digest-addressed images). Capture dependency lock/SBOM or retain the built image: pinned top-level npm packages alone do not guarantee bit-identical transitive dependencies. Inspect `codex --help`, `codex exec --help`, installed skill discovery, `openspec --version`, and Axiom version before use. Check Docker sandbox compatibility using a non-provider command; if the selected Codex cannot run workspace-write in this container, stop and review isolation design, do not quietly weaken it. Verify native approval requirements and the framework skill entrypoint in a separately approved pilot. Agent setup commands are offline; failure counts as setup failure, not coding failure.

## Free checks

```sh
cd benchmarks/live
python -m unittest -v
node --check judge.cjs
python runner.py --repeats 4
```

Before scoring, validate the judge in isolation against the blank starter (feature must fail), committed app (feature must pass, undo must fail), independently written undo positive control (both must pass), and seeded mutations (unsafe markup, dropped persistence, broken duplicate identity, broken undo order; each must fail appropriate suite). The positive undo control and browser mutation runs are not yet supplied/executed. Do not treat syntax checking as browser validation. Example judge invocation with a copied app directory:

```sh
docker run --rm --network none -v "$PWD/../todo/app:/work:ro" "$JUDGE_IMAGE" node /opt/judge/judge.cjs feature
```

## Live execution (NOT authorized yet)

Fill a copy of config.example.json. Use 1 replicate for a separately authorized compatibility pilot (8 calls to Codex sessions, not eight individual API requests); 4 replicates (32 sessions) for initial balanced comparison; 8 or more for stronger evidence. Config repeats must match CLI. Inspect plan and approve exact hash. `provider_network` requires a separately configured egress-restricted network. Key passed only into agent container, not judge; use a scoped disposable project key and rotate after use. Run serially with a dedicated billing scope. Never use an unrestricted production credential. This harness does not guarantee hard billing cutoff or account for hidden retries/subagent calls. Stop if provider reporting or sandbox compatibility fails.

```sh
python runner.py --config config.approved.json --repeats 4
# Only AFTER explicit authorization and external ceiling verification:
python runner.py --config config.approved.json --repeats 4 --execute --approval APPROVED_SHA256 --out live-results
python summarize.py live-results
```

## Evidence and costing

Raw Codex JSONL, stderr, setup/grade logs, app submission, working tree and seed file hashes retained. `turn.completed` usage is provider-derived client telemetry, not the replay tokenizer. It may omit interrupted attempts, retries, compaction or delegated usage; verify against provider-side request/usage export before treating totals as complete. Missing usage remains null. Calculated USD uses uncached input, cached input and output rates; reasoning is included in output, never charged twice. Cache-write charges, tools, taxes, subscription costs and unreported calls are not included. Example rates must be replaced. Record provider tier and invoice/export. Actual billed cost is intentionally null until operator reconciles provider export and allocation. Use one isolated project per run or provider request IDs with verifiable per-run allocation; a single project total does not justify per-run costs. `billing.py` preserves the evidence hash and marks the allocation operator-reconciled, not independently validated. CSV mapping columns: run_id,billed_cost_usd,provider_project_or_request_ids. Do not allocate by assumed token share. Keep source export private. Example:

```sh
python billing.py live-results allocation.csv provider-export.csv > reconciled.json
python summarize.py reconciled.json
```

Report all attempts, timeout/setup/infrastructure failures separately, correctness and regression suite passes, provider usage coverage, median elapsed, total billed cost and cost per successful delivery including failures. Do not publish a superiority claim unless independently validated provider coverage and test controls pass. The judge currently records per-suite binary scores; add finer case reporting and paired bootstrap confidence intervals for publication. Pilot is exploratory. Approval and interactive/delegated workflow differences are a limitation; a second native multi-agent track requires comprehensive provider attribution and identical permissions.
