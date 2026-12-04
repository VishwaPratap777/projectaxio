"""Replay a one-line fix and count workflow context with tiktoken 0.12.0.

Run with isolated tool configuration, OpenSpec 2.3.0, and a built Axiom binary.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

import tiktoken

ENCODING = tiktoken.get_encoding("o200k_base")
REQUEST = "Accept a reservation for exactly the number of seats remaining."
CRITERION = "An exact-capacity request succeeds, while zero and over-capacity requests still fail."
CHANGE = "accept-exact-capacity"
REGRESSION = "capacity regression"
SOURCE = "def can_reserve(requested, remaining):\n    return 0 < requested < remaining\n"
FIXED = SOURCE.replace("requested < remaining", "requested <= remaining")
TEST = """from seats import can_reserve

assert can_reserve(2, 3)
assert can_reserve(3, 3), "an exact-capacity request should succeed"
assert not can_reserve(4, 3)
assert not can_reserve(0, 3)
"""

ARTIFACTS = {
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

    def run(self, *args, record=False, expected=0):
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

    def result(self, base):
        assert self.run("git", "rev-parse", "HEAD").stdout.strip() == base
        patch = self.run("git", "diff", "--numstat", "HEAD", "--", "seats.py").stdout.strip()
        assert patch == "1\t1\tseats.py", patch
        assert (self.root / "seats.py").read_text(encoding="utf-8") == FIXED
        self.run("git", "diff", "--exit-code", "HEAD", "--", "regression.py")
        return {
            "instructions": tokens(self.instructions),
            "cli_stdout": tokens(self.output),
            "task_documents": tokens(self.documents),
            "scored_context": tokens(self.instructions + self.output + self.documents),
            "regression": "failed before, passed after",
            "code_diff": "+1/-1",
        }

    def check_regression(self, expected):
        result = self.run("python3", "-B", "regression.py", expected=expected)
        if expected:
            assert "an exact-capacity request should succeed" in result.stderr


def axiom_replay(replay, executable, base):
    def run(*args, **kwargs):
        return replay.run(executable, *args, record=True, **kwargs).stdout

    replay.run(executable, "init")
    replay.run(executable, "install", "codex")
    replay.skill("axiom")
    for stage in ("debug", "implement", "review", "verify"):
        replay.instructions.append(replay.run(executable, "guide", stage).stdout)
    write(replay.root / ".git/info/exclude", "/.agents/\n")
    write(replay.root / ".devflow/config.toml", f"""[[checks]]
name = "{REGRESSION}"
category = "functionality"
argv = ["python3", "-B", "regression.py"]
""")
    replay.check_regression(expected=1)
    task = json.loads(run("fix", REQUEST, "--path", "seats.py"))["result"]["task"]
    assert task["route"]["mode"] == "fast"
    task_id = task["id"]
    run("context", "can_reserve", "--task", task_id)
    run("specify", task_id, "--criterion", CRITERION, "--criterion-check", f"1={REGRESSION}",
        "--root-cause", "The upper bound excludes equality.", "--root-cause-source", "seats.py:2")
    write(replay.root / "seats.py", FIXED)

    review = json.loads(run("review", task_id))["result"]
    reviewed = {
        "functionality": ("Existing test covers below, equal, above, and zero capacity.",
                          f'{{kind = "check", name = "{REGRESSION}"}}'),
        "edge_cases": ("Exact capacity is the changed boundary; zero and overflow are covered.",
                       f'{{kind = "check", name = "{REGRESSION}"}}'),
        "error_handling": ("The predicate keeps its boolean return contract.",
                           '{kind = "source", location = "seats.py:2"}'),
        "maintainability": ("The patch changes only the comparison.",
                            '{kind = "source", location = "seats.py:2"}'),
    }
    report = []
    for aspect in review["required_review_aspects"]:
        if aspect in reviewed:
            note, evidence = reviewed[aspect]
            report.append(f'[aspects.{aspect}]\noutcome = "checked"\nnote = "{note}"\nevidence = [{evidence}]\n')
        else:
            report.append(f'[aspects.{aspect}]\noutcome = "not_applicable"\nnote = "The patch only changes an integer comparison in a pure predicate."\n')
    report = "\n".join(report)
    replay.documents.append(report)
    write(replay.root / ".devflow/review.toml", report)
    run("review", task_id, "--record", ".devflow/review.toml",
        "--snapshot", review["quality"]["snapshot"])
    pending = json.loads(run("verify", task_id, expected=1))["result"]
    verified = json.loads(run("verify", task_id, "--approve-config", pending["config_digest"]))
    assert verified["result"]["delivery_ready"] is True
    assert json.loads(run("complete", task_id))["result"]["stage"] == "complete"
    replay.check_regression(expected=0)
    return replay.result(base)


def openspec_replay(replay, executable, base):
    def run(*args):
        return replay.run(executable, *args, record=True).stdout

    setup = replay.run(executable, "init", "--scope", "project", "--profile", "core", "--tools", "codex")
    try:
        for name in ("openspec-propose", "openspec-apply-change", "openspec-archive-change"):
            replay.skill(name)
    except RuntimeError as error:
        installed = [str(path.relative_to(replay.root)) for path in replay.root.rglob("SKILL.md")]
        raise RuntimeError(f"{error}; installed: {installed}\n{setup.stdout}\n{setup.stderr}") from None
    replay.check_regression(expected=1)
    run("new", "change", CHANGE)
    run("status", "--change", CHANGE, "--json")
    directory = replay.root / "openspec" / "changes" / CHANGE
    for artifact, (name, text) in ARTIFACTS.items():
        run("instructions", artifact, "--change", CHANGE, "--json")
        write(directory / name, text)
        replay.documents.append(text)
    run("instructions", "apply", "--change", CHANGE, "--json")
    write(replay.root / "seats.py", FIXED)
    replay.check_regression(expected=0)
    task_path = directory / "tasks.md"
    write(task_path, task_path.read_text(encoding="utf-8").replace("[ ]", "[x]"))
    run("validate", CHANGE, "--strict")
    run("instructions", "archive", "--change", CHANGE, "--json")
    run("archive", CHANGE, "--yes")
    assert list((replay.root / "openspec/changes/archive").glob(f"*-{CHANGE}"))
    return replay.result(base)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--axiom", required=True, type=Path)
    parser.add_argument("--openspec", required=True, type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="axiom-tiny-fix-") as temp:
        workspace = Path(temp).resolve()
        env = {
            **os.environ, "XDG_CONFIG_HOME": str(workspace / "config"),
            "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_AUTHOR_DATE": "2026-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2026-01-01T00:00:00Z",
            "NO_COLOR": "1", "OPENSPEC_TELEMETRY": "0",
        }
        fixture = workspace / "fixture"
        fixture.mkdir()
        common = Replay(fixture, workspace, env)
        common.run("git", "init", "-b", "main")
        write(fixture / "seats.py", SOURCE)
        write(fixture / "regression.py", TEST)
        common.run("git", "add", ".")
        common.run("git", "-c", "user.name=Benchmark", "-c", "user.email=benchmark@example.invalid",
                   "commit", "-m", "Seed the exact-capacity fixture")
        base = common.run("git", "rev-parse", "HEAD").stdout.strip()
        axiom = Replay(workspace / "axiom", workspace, env)
        openspec = Replay(workspace / "openspec", workspace, env)
        for replay in (axiom, openspec):
            common.run("git", "clone", "--quiet", str(fixture), str(replay.root))
        version = openspec.run(str(args.openspec.resolve()), "--version").stdout.strip()
        assert version == "2.3.0", version
        print(json.dumps({
            "tokenizer": "o200k_base",
            "openspec_version": version,
            "fixture_revision": base,
            "axiom": axiom_replay(axiom, str(args.axiom.resolve()), base),
            "openspec": openspec_replay(openspec, str(args.openspec.resolve()), base),
        }, sort_keys=True))


if __name__ == "__main__":
    main()
