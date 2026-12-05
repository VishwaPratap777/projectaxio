"""Measure three scripted workflows building the same browser-based todo app."""
import argparse
from itertools import permutations
import json
import os
from pathlib import Path
from statistics import median
import tempfile
from time import perf_counter_ns

from tiny_fix import Replay, tokens, write

TODO = Path(__file__).resolve().parent / "todo"
FILES = ("app.js", "index.html", "styles.css")
CHANGE = "create-local-todo"
REQUEST = "Build a local todo app to add, complete, filter, and delete tasks."
CRITERIA = (
    "Trim new task titles, reject blank entries, and show titles as plain text.",
    "Users can complete, reopen, filter, and delete tasks.",
    "Task changes survive a reload and malformed saved data can be recovered.",
)
PLAN = "Build a responsive HTML form and list, wire task actions and storage, then run browser acceptance checks."
DESIGN = """## Context

The starter has an empty page and a browser acceptance suite.

## Goals / Non-Goals

Support local task CRUD and persistence in one browser. Account sync is out of scope.

## Decisions

Use native form controls, plain text DOM rendering, and localStorage.

## Risks / Trade-offs

Check malformed storage, keyboard focus, and behavior on a narrow viewport.
"""
TASKS = """## 1. Build and verify the todo app

- [ ] 1.1 Create the form, task list, and filter controls.
- [ ] 1.2 Add in-browser task actions and storage.
- [ ] 1.3 Run the browser acceptance suite.
"""
OPENSPEC_ARTIFACTS = {
    "proposal": ("proposal.md", """## Why

Users need a lightweight task list stored in their browser.

## What Changes

- Add, complete, filter, and delete tasks.
- Restore saved state on reload.

## Capabilities

### New Capabilities

- `local-todo`: Manage tasks in one browser.

### Modified Capabilities

None.

## Impact

The change adds a static HTML, CSS, and JavaScript app.
"""),
    "specs": ("specs/local-todo/spec.md", """## ADDED Requirements

### Requirement: Manage tasks locally

The app SHALL add, complete, filter, delete, and save tasks in the browser.

#### Scenario: Restore a completed task

- **WHEN** a user adds a task, checks it off, and reloads the page
- **THEN** the task remains visible and completed
"""),
    "design": ("design.md", DESIGN),
    "tasks": ("tasks.md", TASKS),
}


def apply_app(replay):
    for name in FILES:
        write(replay.root / name, (TODO / "app" / name).read_text(encoding="utf-8"))


def browser_check(replay, check, expected=0):
    result = replay.run(*check, expected=expected)
    if expected:
        assert "todo controls are absent in the starter" in result.stderr
    else:
        assert "Todo browser checks passed" in result.stdout


def axiom_workflow(replay, cli, check):
    replay.run(cli, "init")
    replay.run(cli, "install", "codex")
    write(replay.root / ".git/info/exclude", "/.agents/\n")
    write(replay.root / ".devflow/config.toml", (
        '[[checks]]\nname = "todo browser checks"\ncategory = "functionality"\n'
        f'argv = {json.dumps(check)}\n'
    ))

    def run(*args, expected=0):
        return json.loads(replay.run(cli, *args, record=True, expected=expected).stdout)["result"]

    def guide(stage):
        replay.instructions.append(replay.run(cli, "guide", stage).stdout)

    started, first_command = perf_counter_ns(), replay.commands
    replay.skill("axiom")
    for stage in ("specify", "plan", "implement"):
        guide(stage)
    browser_check(replay, check, expected=1)
    args = [item for name in FILES for item in ("--path", name)]
    criteria = [item for criterion in CRITERIA for item in ("--criterion", criterion)]
    task = run("build", REQUEST, *args, *criteria, "--plan", PLAN)["task"]
    assert task["route"]["mode"] == "standard"
    identifier = task["id"]
    mappings = [item for number in range(1, len(CRITERIA) + 1)
                for item in ("--criterion-check", f"{number}=todo browser checks")]
    run("specify", identifier, *mappings)
    apply_app(replay)

    guide("review")
    review = run("review", identifier)
    covered = {
        "functionality": "The browser suite exercises task actions and filters.",
        "edge_cases": "The suite covers blank input, markup, and bad stored JSON.",
        "compatibility": "The app is exercised in Chromium at a mobile viewport.",
        "reliability": "Reload restores completed tasks and preserves deletions.",
        "data_integrity": "The browser check confirms state persists without restoring deleted tasks.",
        "error_handling": "Malformed JSON resets the list without a page error.",
    }
    source_notes = {
        "security": ("Task names are rendered as plain text.", "app.js"),
        "performance": ("A task action updates the visible list in one pass.", "app.js"),
        "architecture": ("The app uses native browser controls and a single local state module.", "index.html"),
        "maintainability": ("Task rendering and storage are implemented in separate functions.", "app.js"),
    }
    sections = []
    for aspect in review["required_review_aspects"]:
        if aspect in covered:
            item = '{kind = "check", name = "todo browser checks"}'
            sections.append(f'[aspects.{aspect}]\noutcome = "checked"\nnote = "{covered[aspect]}"\nevidence = [{item}]')
        elif aspect in source_notes:
            note, path = source_notes[aspect]
            text = (TODO / "app" / path).read_text(encoding="utf-8").splitlines()
            term = {
                "security": "title.textContent",
                "performance": "const rows =",
                "architecture": "<script",
                "maintainability": "function saveTasks",
            }[aspect]
            line = next(i for i, entry in enumerate(text, 1) if term in entry)
            item = f'{{kind = "source", location = "{path}:{line}"}}'
            sections.append(f'[aspects.{aspect}]\noutcome = "checked"\nnote = "{note}"\nevidence = [{item}]')
        else:
            note = {
                "dependencies": "The app ships plain browser assets with no runtime packages.",
                "test_integrity": "The independent acceptance suite is external to the application patch.",
                "concurrency": "The app targets a single tab and has no concurrent operation contract.",
            }[aspect]
            sections.append(f'[aspects.{aspect}]\noutcome = "not_applicable"\nnote = "{note}"')
    report = "\n\n".join(sections) + "\n"
    replay.documents.append(report)
    write(replay.root / ".devflow/review.toml", report)
    run("review", identifier, "--record", ".devflow/review.toml", "--snapshot", review["quality"]["snapshot"])
    guide("verify")
    pending = run("verify", identifier, expected=1)
    verified = run("verify", identifier, "--approve-config", pending["config_digest"])
    assert verified["delivery_ready"] and verified["evidence"]["checks"][0]["status"] == "passed"
    assert run("complete", identifier)["stage"] == "complete"
    return perf_counter_ns() - started, replay.commands - first_command


def openspec_workflow(replay, cli, check):
    replay.run(cli, "init", "--scope", "project", "--profile", "core", "--tools", "codex")

    def run(*args):
        return replay.run(cli, *args, record=True)

    started, first_command = perf_counter_ns(), replay.commands
    for name in ("openspec-propose", "openspec-apply-change", "openspec-archive-change"):
        replay.skill(name)
    browser_check(replay, check, expected=1)
    run("new", "change", CHANGE)
    run("status", "--change", CHANGE, "--json")
    change_dir = replay.root / "openspec" / "changes" / CHANGE
    for artifact, (name, document) in OPENSPEC_ARTIFACTS.items():
        run("instructions", artifact, "--change", CHANGE, "--json")
        write(change_dir / name, document)
        replay.documents.append(document)
    run("instructions", "apply", "--change", CHANGE, "--json")
    apply_app(replay)
    browser_check(replay, check)
    write(change_dir / "tasks.md", TASKS.replace("[ ]", "[x]"))
    run("validate", CHANGE, "--strict")
    run("instructions", "archive", "--change", CHANGE, "--json")
    run("archive", CHANGE, "--yes")
    assert list((replay.root / "openspec" / "changes" / "archive").glob(f"*-{CHANGE}"))
    return perf_counter_ns() - started, replay.commands - first_command


def superpowers_workflow(replay, skills, check):
    started, first_command = perf_counter_ns(), replay.commands
    for name in ("using-superpowers", "brainstorming", "writing-plans",
                 "executing-plans", "test-driven-development", "verification-before-completion"):
        replay.instructions.append((skills / name / "SKILL.md").read_text(encoding="utf-8"))
    platform = skills / "using-superpowers" / "references" / "codex-tools.md"
    replay.instructions.append(platform.read_text(encoding="utf-8"))
    replay.run("git", "show", "HEAD:index.html", record=True)
    for name, document in (("design", DESIGN), ("plan", "# Todo implementation\n\n" + PLAN + "\n\n" + TASKS)):
        replay.documents.append(document)
        write(replay.root / ".benchmark" / f"{name}.md", document)
    browser_check(replay, check, expected=1)
    apply_app(replay)
    replay.run("git", "diff", "--check", record=True)
    browser_check(replay, check)
    return perf_counter_ns() - started, replay.commands - first_command


def summarize(replay, revision, elapsed, commands):
    assert replay.run("git", "rev-parse", "HEAD").stdout.strip() == revision
    assert sorted(replay.run("git", "diff", "--name-only", "HEAD").stdout.splitlines()) == list(FILES)
    untracked = replay.run("git", "ls-files", "--others", "--exclude-standard", "-z").stdout
    assert all(path.startswith((".agents/", ".benchmark/", ".devflow/", "openspec/"))
               for path in untracked.split("\0") if path)
    for name in FILES:
        assert (replay.root / name).read_bytes() == (TODO / "app" / name).read_bytes()
    sizes = {
        "instructions": tokens(replay.instructions),
        "cli_stdout": tokens(replay.output),
        "task_documents": tokens(replay.documents),
    }
    return elapsed / 1_000_000, {
        **sizes, "scored_context": sum(sizes.values()), "workflow_commands": commands,
        "authored_documents": len(replay.documents),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("axiom", "openspec", "superpowers", "playwright"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    args = parser.parse_args()
    check = ["node", str(TODO / "browser-check.cjs"), str(args.playwright.resolve())]
    workflows = {
        "axiom": (axiom_workflow, str(args.axiom.resolve())),
        "openspec": (openspec_workflow, str(args.openspec.resolve())),
        "superpowers": (superpowers_workflow, args.superpowers.resolve() / "skills"),
    }
    with tempfile.TemporaryDirectory(prefix="axiom-todo-") as temp:
        workspace = Path(temp).resolve()
        env = {
            **os.environ, "XDG_CONFIG_HOME": str(workspace / "config"), "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": os.devnull, "GIT_AUTHOR_DATE": "2026-01-01T00:00:00Z",
            "GIT_COMMITTER_DATE": "2026-01-01T00:00:00Z", "NO_COLOR": "1", "OPENSPEC_TELEMETRY": "0",
        }
        seed = workspace / "seed"
        seed.mkdir()
        common = Replay(seed, workspace, env)
        common.run("git", "init", "-b", "main")
        for name in FILES:
            contents = "<!doctype html><html lang='en'><title>Todo starter</title><h1>Todo starter</h1></html>\n" if name == "index.html" else ""
            write(seed / name, contents)
        common.run("git", "add", ".")
        common.run("git", "-c", "user.name=Benchmark", "-c", "user.email=benchmark@example.invalid",
                   "commit", "-m", "Seed the todo app starter")
        revision = common.run("git", "rev-parse", "HEAD").stdout.strip()
        assert common.run(str(args.openspec.resolve()), "--version").stdout.strip() == "2.3.0"
        upstream = ["git", "-C", str(args.superpowers.resolve())]
        superpowers_revision = common.run(*upstream, "rev-parse", "HEAD").stdout.strip()
        assert superpowers_revision == common.run(*upstream, "rev-parse", "v7.0.2^{commit}").stdout.strip()
        runs = {name: [] for name in workflows}
        for number, order in enumerate(permutations(workflows), 1):
            for name in order:
                replay = Replay(workspace / f"{name}-{number}", workspace, env)
                common.run("git", "clone", "--quiet", str(seed), str(replay.root))
                workflow, tool = workflows[name]
                elapsed, commands = workflow(replay, tool, check)
                runs[name].append(summarize(replay, revision, elapsed, commands))
        result = {"fixture_revision": revision, "superpowers_revision": superpowers_revision, "tools": {}}
        for name, results in runs.items():
            samples, counts = zip(*results)
            assert all(count == counts[0] for count in counts), f"Unstable context metrics for {name}"
            result["tools"][name] = {
                **counts[0], "median_ms": round(median(samples), 1),
                "sample_ms": [round(sample, 1) for sample in samples], "verified_runs": len(samples),
            }
        print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    main()
