"""Replay three one-line fixes and measure workflow context, speed, and verification.

Run with a built Axiom binary, OpenSpec 2.3.0, and Superpowers v7.0.2 skills.
"""
import argparse
import ast
from dataclasses import dataclass
from itertools import permutations
import json
import os
from pathlib import Path
import re
from statistics import median
import subprocess
import tempfile
from time import perf_counter_ns

import tiktoken

ENCODING = tiktoken.get_encoding("o200k_base")
ROUNDS = 12
CAPACITY_SOURCE = "def can_reserve(requested, remaining):\n    return 0 < requested < remaining\n"
CAPACITY_TEST = """from seats import can_reserve

assert can_reserve(2, 3)
assert can_reserve(3, 3), "an exact-capacity request should succeed"
assert not can_reserve(4, 3)
assert not can_reserve(0, 3)
"""

CAPACITY_ARTIFACTS = {
    "proposal": ("proposal.md", """## Why

A request for all remaining seats is rejected.

## What Changes

- Accept positive requests equal to remaining capacity.

## Capabilities

### New Capabilities

- `seat-reservations`: Check requested seats against remaining capacity.

### Modified Capabilities

None.

## Impact

The reservation predicate and its existing boundary test.
"""),
    "specs": ("specs/seat-reservations/spec.md", """## ADDED Requirements

### Requirement: Accept available capacity

The reservation predicate SHALL accept positive requests within available capacity.

#### Scenario: Request exactly equals remaining capacity

- **WHEN** a customer requests the exact number of remaining seats
- **THEN** the request is accepted
"""),
    "design": ("design.md", """## Context

The upper capacity comparison is exclusive.

## Goals / Non-Goals

Make the upper bound inclusive and preserve the lower bound.

## Decisions

Use an inclusive comparison. The existing regression exercises both bounds.

## Risks / Trade-offs

Check that over-capacity requests still fail.
"""),
    "tasks": ("tasks.md", """## 1. Capacity boundary

- [ ] 1.1 Make the upper bound inclusive.
- [ ] 1.2 Run the existing capacity regression.
"""),
}


@dataclass(frozen=True)
class Fixture:
    name: str
    change: str
    path: str
    symbol: str
    request: str
    criterion: str
    cause: str
    source: str
    fixed: str
    test: str
    failure: str

    @property
    def check(self):
        return f"{self.name} regression"


FIXTURES = (
    Fixture(
        "capacity", "accept-exact-capacity", "seats.py", "can_reserve",
        "Accept a reservation for exactly the number of seats remaining.",
        "An exact-capacity request succeeds, while zero and over-capacity requests still fail.",
        "The upper bound excludes equality.",
        CAPACITY_SOURCE, CAPACITY_SOURCE.replace("requested < remaining", "requested <= remaining"),
        CAPACITY_TEST, "an exact-capacity request should succeed",
    ),
    Fixture(
        "label", "normalize-display-label", "labels.py", "display_label",
        "Treat whitespace-only display labels as missing and trim valid labels.",
        "Whitespace-only, empty, and missing labels use the fallback; valid labels are trimmed.",
        "The truthiness check runs on the untrimmed input.",
        'def display_label(text: str | None) -> str:\n    return text or "Unknown"\n',
        'def display_label(text: str | None) -> str:\n    return (text or "").strip() or "Unknown"\n',
        """from labels import display_label

assert display_label("  ") == "Unknown", "whitespace-only labels should use the fallback"
assert display_label("  Ada  ") == "Ada"
assert display_label("") == "Unknown"
assert display_label(None) == "Unknown"
assert display_label("Ada") == "Ada"
""",
        "whitespace-only labels should use the fallback",
    ),
    Fixture(
        "retry", "respect-zero-retry-delay", "retry.py", "retry_delay",
        "Honor a retry delay of zero instead of replacing it with the default.",
        "A zero or positive override is preserved, while a missing override uses the default.",
        "The fallback uses truthiness and treats zero as absent.",
        'def retry_delay(override: int | None, default: int = 5) -> int:\n    return override or default\n',
        'def retry_delay(override: int | None, default: int = 5) -> int:\n    return default if override is None else override\n',
        """from retry import retry_delay

assert retry_delay(0) == 0, "an explicit zero delay should be honored"
assert retry_delay(0, default=8) == 0
assert retry_delay(2) == 2
assert retry_delay(None) == 5
assert retry_delay(None, default=8) == 8
""",
        "an explicit zero delay should be honored",
    ),
)


def artifacts(fixture):
    if fixture.name == "capacity":
        return CAPACITY_ARTIFACTS
    return {
        "proposal": ("proposal.md", f"""## Why

{fixture.cause}

## What Changes

- {fixture.request}

## Capabilities

### New Capabilities

- `{fixture.change}`: {fixture.criterion}

### Modified Capabilities

None.

## Impact

The change affects `{fixture.path}` and is covered by the existing regression.
"""),
        "specs": (f"specs/{fixture.change}/spec.md", f"""## ADDED Requirements

### Requirement: Preserve valid inputs and handle the edge case

The implementation SHALL satisfy the expected behavior below.

#### Scenario: Process the input described by the regression

- **WHEN** a caller supplies the input from the targeted regression
- **THEN** the following behavior is observed: {fixture.criterion}
"""),
        "design": ("design.md", f"""## Context

{fixture.cause}

## Goals / Non-Goals

{fixture.request} Preserve unaffected inputs.

## Decisions

Change the return expression in `{fixture.path}`.

## Risks / Trade-offs

Run the existing regression to check unaffected callers.
"""),
        "tasks": ("tasks.md", f"""## 1. Correct {fixture.symbol}

- [ ] 1.1 Update the return expression.
- [ ] 1.2 Run the existing regression.
"""),
    }


def tokens(texts):
    return sum(len(ENCODING.encode_ordinary(text)) for text in texts)


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


class Replay:
    def __init__(self, root, workspace, env):
        self.root = root
        self.workspace = workspace
        self.env = env
        self.instructions = []
        self.output = []
        self.documents = []
        self.commands = 0

    def run(self, *args, record=False, expected=0):
        self.commands += 1
        result = subprocess.run(
            args, cwd=self.root, env=self.env, capture_output=True, text=True,
            timeout=45, stdin=subprocess.DEVNULL,
        )
        if result.returncode != expected:
            raise RuntimeError(
                f"{args!r} exited {result.returncode}, expected {expected}\n"
                f"{result.stdout}\n{result.stderr}"
            )
        if record:
            self.output.append(self.normalize(result.stdout))
        return result

    def normalize(self, text):
        name, _, round_number = self.root.name.rpartition("-")
        if round_number.isdecimal():
            text = re.sub(rf"\b{re.escape(self.root.name)}\b", name, text)
        text = text.replace(str(self.workspace), "<workspace>")
        text = re.sub(r"\btask-[A-Za-z0-9]{6}\b", "task-BENCH1", text)
        text = re.sub(r"\b[0-9a-f]{40,64}\b", "<digest>", text)
        text = re.sub(r'("(?:started_at|finished_at|duration_ms)":\s*)\d+', r"\g<1>0", text)
        return re.sub(r"\b\d{4}-\d{2}-\d{2}\b", "<date>", text)

    def skill(self, name):
        candidates = sorted(self.root.glob(f".*/skills/{name}/SKILL.md"))
        if len(candidates) != 1:
            raise RuntimeError(f"Expected one installed {name} skill, found {candidates}")
        self.instructions.append(candidates[0].read_text(encoding="utf-8"))

    def result(self, fixture, base, started_at, first_command):
        elapsed_ns = perf_counter_ns() - started_at
        workflow_commands = self.commands - first_command
        assert self.run("git", "rev-parse", "HEAD").stdout.strip() == base
        patch = self.run("git", "diff", "--numstat", "HEAD").stdout.strip()
        assert patch == f"1\t1\t{fixture.path}", patch
        assert (self.root / fixture.path).read_text(encoding="utf-8") == fixture.fixed
        untracked = self.run("git", "ls-files", "--others", "--exclude-standard", "-z").stdout
        unexpected = [name for name in untracked.split("\0")
                      if name and not name.startswith((".agents/", ".devflow/", "openspec/"))]
        assert not unexpected, unexpected
        return {
            "instructions": tokens(self.instructions),
            "cli_stdout": tokens(self.output),
            "task_documents": tokens(self.documents),
            "scored_context": tokens(self.instructions + self.output + self.documents),
            "workflow_commands": workflow_commands,
            "authored_documents": len(self.documents),
            "regression": "failed before, passed after",
            "code_diff": "+1/-1",
            "unexpected_source_files": len(unexpected),
            "elapsed_ns": elapsed_ns,
        }

    def check_regression(self, fixture, expected):
        result = self.run("python3", "-B", "regression.py", expected=expected)
        if expected:
            assert fixture.failure in result.stderr


def axiom_replay(replay, executable, fixture, base):
    def run(*args, **kwargs):
        return replay.run(executable, *args, record=True, **kwargs).stdout

    replay.run(executable, "init")
    replay.run(executable, "install", "codex")
    write(replay.root / ".git/info/exclude", "/.agents/\n")
    write(replay.root / ".devflow/config.toml", f"""[[checks]]
name = "{fixture.check}"
category = "functionality"
argv = ["python3", "-B", "regression.py"]
""")
    started, first_command = perf_counter_ns(), replay.commands
    replay.skill("axiom")
    for stage in ("debug", "implement", "review", "verify"):
        replay.instructions.append(replay.run(executable, "guide", stage).stdout)
    replay.check_regression(fixture, expected=1)
    task = json.loads(run("fix", fixture.request, "--path", fixture.path))["result"]["task"]
    assert task["route"]["mode"] == "fast"
    task_id = task["id"]
    run("context", fixture.symbol, "--task", task_id)
    run("specify", task_id, "--criterion", fixture.criterion, "--criterion-check", f"1={fixture.check}",
        "--root-cause", fixture.cause, "--root-cause-source", f"{fixture.path}:2")
    write(replay.root / fixture.path, fixture.fixed)

    review = json.loads(run("review", task_id))["result"]
    check = f'{{kind = "check", name = "{fixture.check}"}}'
    source = f'{{kind = "source", location = "{fixture.path}:2"}}'
    reviewed = {
        "functionality": ("Existing regression checks expected behavior.", check),
        "edge_cases": (fixture.criterion, check),
        "error_handling": ("The existing return type remains unchanged.", source),
        "maintainability": ("The patch changes one return expression.", source),
    }
    report = []
    for aspect in review["required_review_aspects"]:
        if aspect in reviewed:
            note, evidence = reviewed[aspect]
            report.append(f'[aspects.{aspect}]\noutcome = "checked"\nnote = "{note}"\nevidence = [{evidence}]\n')
        else:
            report.append(f'[aspects.{aspect}]\noutcome = "not_applicable"\nnote = "The change is confined to a pure return expression with no other affected surface."\n')
    report = "\n".join(report)
    replay.documents.append(report)
    write(replay.root / ".devflow/review.toml", report)
    run("review", task_id, "--record", ".devflow/review.toml",
        "--snapshot", review["quality"]["snapshot"])
    pending = json.loads(run("verify", task_id, expected=1))["result"]
    verified = json.loads(run("verify", task_id, "--approve-config", pending["config_digest"]))
    assert verified["result"]["delivery_ready"] is True
    assert json.loads(run("complete", task_id))["result"]["stage"] == "complete"
    replay.check_regression(fixture, expected=0)
    return replay.result(fixture, base, started, first_command)


def openspec_replay(replay, executable, fixture, base):
    def run(*args):
        return replay.run(executable, *args, record=True).stdout

    setup = replay.run(executable, "init", "--scope", "project", "--profile", "core", "--tools", "codex")
    started, first_command = perf_counter_ns(), replay.commands
    try:
        for name in ("openspec-propose", "openspec-apply-change", "openspec-archive-change"):
            replay.skill(name)
    except RuntimeError as error:
        installed = [str(path.relative_to(replay.root)) for path in replay.root.rglob("SKILL.md")]
        raise RuntimeError(f"{error}; installed: {installed}\n{setup.stdout}\n{setup.stderr}") from None
    replay.check_regression(fixture, expected=1)
    run("new", "change", fixture.change)
    run("status", "--change", fixture.change, "--json")
    directory = replay.root / "openspec" / "changes" / fixture.change
    for artifact, (name, text) in artifacts(fixture).items():
        run("instructions", artifact, "--change", fixture.change, "--json")
        write(directory / name, text)
        replay.documents.append(text)
    run("instructions", "apply", "--change", fixture.change, "--json")
    write(replay.root / fixture.path, fixture.fixed)
    replay.check_regression(fixture, expected=0)
    task_path = directory / "tasks.md"
    write(task_path, task_path.read_text(encoding="utf-8").replace("[ ]", "[x]"))
    run("validate", fixture.change, "--strict")
    run("instructions", "archive", "--change", fixture.change, "--json")
    run("archive", fixture.change, "--yes")
    assert list((replay.root / "openspec/changes/archive").glob(f"*-{fixture.change}"))
    return replay.result(fixture, base, started, first_command)


def superpowers_replay(replay, skills, fixture, base):
    def load(selection):
        replay.instructions.append((skills / selection).read_text(encoding="utf-8"))

    started, first_command = perf_counter_ns(), replay.commands
    load("using-superpowers/SKILL.md")
    load("using-superpowers/references/codex-tools.md")
    load("systematic-debugging/SKILL.md")
    replay.run("git", "log", "-1", "--oneline", "--", fixture.path, record=True)
    source = replay.run("git", "show", f"HEAD:{fixture.path}", record=True)
    assert source.stdout == fixture.source
    replay.run("git", "show", "HEAD:regression.py", record=True)

    load("test-driven-development/SKILL.md")
    replay.check_regression(fixture, expected=1)
    write(replay.root / fixture.path, fixture.fixed)
    replay.check_regression(fixture, expected=0)

    load("verification-before-completion/SKILL.md")
    replay.run("git", "diff", "--check", record=True)
    replay.check_regression(fixture, expected=0)
    return replay.result(fixture, base, started, first_command)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--axiom", required=True, type=Path)
    parser.add_argument("--openspec", required=True, type=Path)
    parser.add_argument("--superpowers", required=True, type=Path, help="Superpowers checkout at tag v7.0.2")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="axiom-tiny-fix-") as temp:
        workspace = Path(temp).resolve()
        env = {
            **os.environ, "XDG_CONFIG_HOME": str(workspace / "config"),
            "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_AUTHOR_DATE": "2026-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2026-01-01T00:00:00Z",
            "NO_COLOR": "1", "OPENSPEC_TELEMETRY": "0",
        }
        common = Replay(workspace, workspace, env)
        superpowers = args.superpowers.resolve()
        superpowers_tag = "v7.0.2"
        superpowers_head = common.run("git", "-C", str(superpowers), "rev-parse", "HEAD").stdout.strip()
        pinned = common.run("git", "-C", str(superpowers), "rev-parse", f"{superpowers_tag}^{{commit}}").stdout.strip()
        assert superpowers_head == pinned, superpowers_head
        tools = {
            "axiom": (axiom_replay, str(args.axiom.resolve())),
            "openspec": (openspec_replay, str(args.openspec.resolve())),
            "superpowers": (superpowers_replay, superpowers / "skills"),
        }
        version = common.run(tools["openspec"][1], "--version").stdout.strip()
        assert version == "2.3.0", version
        cases = [run_case(workspace, env, tools, fixture) for fixture in FIXTURES]
        print(json.dumps({
            "tokenizer": "o200k_base",
            "openspec_version": version,
            "superpowers_version": superpowers_tag,
            "superpowers_revision": superpowers_head,
            "rounds": ROUNDS,
            "cases": cases,
        }, sort_keys=True))


def run_case(workspace, env, tools, fixture):
    case_dir = workspace / fixture.name
    seed = case_dir / "fixture"
    seed.mkdir(parents=True)
    common = Replay(seed, case_dir, env)
    common.run("git", "init", "-b", "main")
    write(seed / fixture.path, fixture.source)
    write(seed / "regression.py", fixture.test)
    common.run("git", "add", ".")
    common.run("git", "-c", "user.name=Benchmark", "-c", "user.email=benchmark@example.invalid",
               "commit", "-m", f"Seed the {fixture.name} fixture")
    base = common.run("git", "rev-parse", "HEAD").stdout.strip()
    results = {name: [] for name in tools}
    orders = list(permutations(tools))
    for round_number in range(ROUNDS):
        for name in orders[round_number % len(orders)]:
            replay = Replay(case_dir / f"{name}-{round_number + 1}", case_dir, env)
            common.run("git", "clone", "--quiet", str(seed), str(replay.root))
            workflow, executable = tools[name]
            results[name].append(workflow(replay, executable, fixture, base))

    summary = {
        "case": fixture.name,
        "fixture_revision": base,
        "assertions": sum(isinstance(node, ast.Assert) for node in ast.walk(ast.parse(fixture.test))),
        "purpose": fixture.request,
    }
    for name, runs in results.items():
        elapsed = [run.pop("elapsed_ns") / 1_000_000 for run in runs]
        assert all(run == runs[0] for run in runs), f"{fixture.name} {name} metrics differed across replays"
        summary[name] = {
            **runs[0],
            "median_ms": round(median(elapsed), 1),
            "min_ms": round(min(elapsed), 1),
            "max_ms": round(max(elapsed), 1),
            "sample_ms": [round(sample, 1) for sample in elapsed],
            "verified_runs": len(runs),
        }
    return summary


if __name__ == "__main__":
    main()
