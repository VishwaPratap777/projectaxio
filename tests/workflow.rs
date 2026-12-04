mod common;

use common::{parse, Repo};
use std::fs;

#[test]
fn bug_workflow_records_current_evidence_and_detects_changed_inputs() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'syntax'\nargv = ['git', 'diff', '--check']\n",
    );

    let task = repo.ok(&["fix", "Correct documentation", "--path", "README.md"]);
    assert_eq!(task["stage"], "specify");
    let id = task["task"]["id"].as_str().unwrap();
    let task = repo.ok(&["specify", id, "--criterion", "Contains the corrected term"]);
    assert_eq!(task["stage"], "debug");
    let unverified = repo.run(&["specify", id, "--root-cause", "Stale term in README"]);
    assert!(!unverified.status.success());
    assert_eq!(repo.ok(&["resume", id])["stage"], "debug");
    let task = repo.ok(&[
        "specify",
        id,
        "--root-cause",
        "Stale term in README",
        "--root-cause-source",
        "README.md:1",
    ]);
    assert_eq!(task["stage"], "implement");
    repo.write("README.md", "corrected term\n");

    let pending = repo.run(&["verify", id]);
    assert!(!pending.status.success());
    let pending = parse(&pending);
    let digest = pending["config_digest"].as_str().unwrap();
    let result = repo.ok(&["verify", id, "--approve-config", digest]);
    assert_eq!(result["evidence"]["checks"][0]["status"], "passed");
    let persisted = repo.ok(&["verify", id]);
    assert_eq!(result, persisted);

    repo.write("README.md", "changed after verification\n");
    let stale = repo.run(&["verify", id]);
    assert!(!stale.status.success());
    assert_eq!(parse(&stale)["status"], "stale");
}

#[test]
fn installation_creates_the_same_entrypoint_in_both_hosts() {
    let repo = Repo::new();
    repo.ok(&["install", "both"]);
    let codex = fs::read(repo.path().join(".agents/skills/axiom/SKILL.md")).unwrap();
    let claude = fs::read(repo.path().join(".claude/skills/axiom/SKILL.md")).unwrap();
    assert_eq!(codex, claude);
    repo.ok(&["install", "both"]);
}

#[test]
fn installation_preserves_a_custom_skill() {
    let repo = Repo::new();
    let path = ".claude/skills/axiom/SKILL.md";
    repo.write(path, "User-owned skill");
    let result = repo.run(&["install", "both"]);
    assert!(!result.status.success());
    assert_eq!(
        fs::read_to_string(repo.path().join(path)).unwrap(),
        "User-owned skill"
    );
    assert!(!repo.path().join(".agents/skills/axiom/SKILL.md").exists());
}

#[test]
fn context_skips_sensitive_and_ignored_paths() {
    let repo = Repo::new();
    repo.write(".gitignore", "local.txt\n");
    repo.write(".env.local", "fixture hidden secret\n");
    repo.write("local.txt", "fixture ignored text\n");
    let results = repo.ok(&["context", "fixture"]);
    let matches = results["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0]["path"], "README.md");
}

#[test]
fn deep_approval_is_bound_to_the_reviewed_plan() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    let task = repo.ok(&[
        "build",
        "Add a migration",
        "--path",
        "migrations",
        "--criterion",
        "Migration can be rolled back",
        "--plan",
        "Test on temporary data",
    ]);
    assert_eq!(task["stage"], "human_review");
    let id = task["task"]["id"].as_str().unwrap();
    assert!(!repo
        .run(&["approve-risk", id, "invalid-digest"])
        .status
        .success());
    let digest = task["task_digest"].as_str().unwrap();
    let approved = repo.ok(&["approve-risk", id, digest]);
    assert_eq!(approved["stage"], "implement");
    let revised = repo.ok(&["specify", id, "--plan", "Change the approved plan"]);
    assert_eq!(revised["stage"], "human_review");
    assert_eq!(revised["risk_approved"], false);
}

#[test]
fn required_migration_checks_cannot_be_replaced_by_general_checks() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'general'\nargv = ['git', 'diff', '--check']\n",
    );
    let task = repo.ok(&[
        "build",
        "Migration of settings",
        "--path",
        "migrations",
        "--criterion",
        "Settings can be restored",
        "--plan",
        "Run migration and rollback",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    repo.ok(&["approve-risk", id, task["task_digest"].as_str().unwrap()]);
    let pending = parse(&repo.run(&["verify", id]));
    let result = repo.run(&[
        "verify",
        id,
        "--approve-config",
        pending["config_digest"].as_str().unwrap(),
    ]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Migration gate"));
}

#[test]
fn passing_commands_need_explicit_acceptance_mappings() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'diff'\ncategory = 'functionality'\nargv = ['git', 'diff', '--check']\n",
    );
    let task = repo.ok(&[
        "build",
        "Check formatting",
        "--criterion",
        "No new whitespace errors",
        "--plan",
        "Run the targeted check",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    let pending = parse(&repo.run(&["verify", id]));
    let digest = pending["config_digest"].as_str().unwrap();
    let checks_only = repo.ok(&["verify", id, "--approve-config", digest]);
    assert_eq!(checks_only["checks_passed"], true);
    assert_eq!(checks_only["acceptance_verified"], false);
    assert!(!repo.run(&["complete", id]).status.success());

    repo.ok(&["specify", id, "--criterion-check", "1=diff"]);
    let mapped = repo.ok(&["verify", id, "--approve-config", digest]);
    assert_eq!(mapped["acceptance_verified"], true);
    assert_eq!(mapped["delivery_ready"], false);
    assert!(!repo.run(&["complete", id]).status.success());
    repo.quality_review(id, "diff", "");
    assert!(!repo.run(&["complete", id]).status.success());
    let reviewed = repo.ok(&["verify", id, "--approve-config", digest]);
    assert_eq!(reviewed["delivery_ready"], true);
    assert_eq!(repo.ok(&["complete", id])["stage"], "complete");
    assert_eq!(repo.ok(&["resume", id])["stage"], "complete");
    repo.write("README.md", "post-delivery change\n");
    assert_eq!(repo.ok(&["resume", id])["stage"], "implement");
}

#[test]
fn rust_definitions_and_calls_are_found_by_symbol_name() {
    let repo = Repo::new();
    repo.write(
        "service.rs",
        "struct Record;\nfn save() {\n}\nfn run() {\n    save();\n}\n",
    );
    let result = repo.ok(&["symbol", "save"]);
    assert_eq!(result["definitions"][0]["path"], "service.rs");
    assert_eq!(result["definitions"][0]["first_line"], 2);
    assert_eq!(result["definitions"][0]["last_line"], 3);
    assert_eq!(result["syntactic_calls"][0]["line"], 5);
}

#[test]
fn tsx_definitions_and_calls_are_found_by_symbol_name() {
    let repo = Repo::new();
    repo.write(
        "Widget.tsx",
        "function Widget() {\n    return <div />;\n}\nexport const view = Widget();\n",
    );
    let result = repo.ok(&["symbol", "Widget"]);
    assert_eq!(result["definitions"][0]["path"], "Widget.tsx");
    assert_eq!(result["definitions"][0]["first_line"], 1);
    assert_eq!(result["syntactic_calls"][0]["line"], 4);
}

#[test]
fn index_refresh_updates_renamed_content_and_removes_deleted_symbols() {
    let repo = Repo::new();
    repo.write("initial.ts", "export function before() {}\n");
    assert_eq!(repo.ok(&["index"])["refresh"]["indexed"], 2);
    assert_eq!(repo.ok(&["index"])["refresh"]["unchanged"], 2);
    fs::rename(repo.path().join("initial.ts"), repo.path().join("next.ts")).unwrap();
    repo.write("next.ts", "export function after() {}\n");
    let refreshed = repo.ok(&["index"]);
    assert_eq!(refreshed["refresh"]["removed"], 1);
    assert_eq!(refreshed["refresh"]["indexed"], 1);
    assert_eq!(
        repo.ok(&["symbol", "before"])["definitions"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        repo.ok(&["symbol", "after"])["definitions"][0]["path"],
        "next.ts"
    );
}

#[test]
fn full_text_search_finds_a_literal_phrase_in_a_non_ast_language() {
    let repo = Repo::new();
    repo.write(
        "search.py",
        "def greeting():\n    return \"a distinct axiom example\"\n",
    );
    let result = repo.ok(&["index", "--search", "distinct axiom"]);
    assert_eq!(result["matches"][0], "search.py");
}

#[test]
fn project_notes_reference_a_revision_and_flag_changed_source() {
    let repo = Repo::new();
    let saved = repo.ok(&[
        "remember",
        "convention",
        "Fixture has a README",
        "README.md",
    ]);
    assert_eq!(saved["note"]["source"], "README.md");
    assert_eq!(saved["note"]["revision"].as_str().unwrap().len(), 40);
    assert_eq!(repo.ok(&["memory", "fixture"])["notes"][0]["stale"], false);
    repo.write("README.md", "a new convention\n");
    assert_eq!(repo.ok(&["memory", "fixture"])["notes"][0]["stale"], true);
    assert!(!repo
        .run(&["remember", "convention", "Uncommitted entry", "README.md"])
        .status
        .success());
}

#[test]
fn a_checkpoint_preserves_the_previous_plan_without_restoring_it() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    let task = repo.ok(&[
        "plan",
        "Design a new command",
        "--criterion",
        "Document input",
        "--plan",
        "Original plan",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    repo.ok(&["checkpoint", id, "before-review"]);
    repo.ok(&["specify", id, "--plan", "Revised plan"]);
    let loaded = repo.ok(&["resume", id, "--checkpoint", "before-review"]);
    assert_eq!(loaded["checkpoint"]["task"]["plan"], "Original plan");
    assert_eq!(loaded["current"]["task"]["plan"], "Revised plan");
    assert_eq!(loaded["task_changed"], true);
}

#[test]
fn text_context_deduplicates_content_and_stays_within_its_payload_budget() {
    let repo = Repo::new();
    repo.write("copy.md", "fixture search term\nfixture search term\n");
    let exact = repo.ok(&["context", "fixture"]);
    assert_eq!(exact["matches"].as_array().unwrap().len(), 1);
    let budget = exact["payload_bytes"].as_u64().unwrap().to_string();
    let limited = repo.ok(&["context", "fixture", "--budget", &budget]);
    assert_eq!(limited["payload_bytes"], exact["payload_bytes"]);
    let empty = repo.ok(&["context", "fixture", "--budget", "2"]);
    assert_eq!(empty["payload_bytes"], 2);
}

#[test]
fn symbol_context_includes_its_definition_and_omits_unrelated_symbols() {
    let repo = Repo::new();
    repo.write(
        "code.ts",
        "function choose() { return 1; }\nfunction unrelated() { return 2; }\n",
    );
    let result = repo.ok(&["symbol", "choose"]);
    let excerpt = result["definitions"][0]["excerpt"].as_str().unwrap();
    assert!(excerpt.contains("return 1"));
    assert!(!excerpt.contains("unrelated"));
}

#[test]
fn stats_keep_context_estimates_separate_from_reported_provider_usage() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    let task = repo.ok(&["fix", "Update fixture"]);
    let id = task["task"]["id"].as_str().unwrap();
    let context = repo.ok(&["context", "fixture", "--task", id]);
    assert_eq!(context["budget_bytes"], 2500);
    let stats = repo.ok(&["stats", id]);
    assert_eq!(stats["usage"]["context_requests"], 1);
    assert_eq!(
        stats["usage"]["estimated_context_tokens"],
        context["estimated_context_tokens"]
    );
    assert!(stats["usage"]["provider_totals"].is_null());

    repo.ok(&[
        "record-usage",
        id,
        "--provider",
        "claude-code",
        "--input",
        "100",
        "--output",
        "20",
        "--cached-input",
        "60",
    ]);
    let stats = repo.ok(&["stats", id]);
    assert_eq!(stats["usage"]["provider_totals"]["input"], 100);
    assert_eq!(stats["usage"]["provider_totals"]["cached_input"], 60);
}

#[test]
fn a_guide_returns_one_stage_without_picking_up_other_workflows() {
    let repo = Repo::new();
    let output = repo.run(&["guide", "debug"]);
    assert!(output.status.success());
    let guide = String::from_utf8(output.stdout).unwrap();
    assert!(guide.starts_with("# debug\n"));
    assert!(guide.contains("--root-cause"));
    assert!(!guide.contains("# implement"));
}

#[test]
fn a_missing_check_is_observed_as_unavailable_and_cannot_complete_the_task() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'missing'\nargv = ['no-such-axiom-test-executable']\n",
    );
    let task = repo.ok(&[
        "build",
        "Check fixtures",
        "--criterion",
        "Check succeeds",
        "--plan",
        "Run it",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    let pending = parse(&repo.run(&["verify", id]));
    let digest = pending["config_digest"].as_str().unwrap();
    let result = repo.run(&["verify", id, "--approve-config", digest]);
    assert!(!result.status.success());
    assert_eq!(
        parse(&result)["evidence"]["checks"][0]["status"],
        "unavailable"
    );
    assert!(!repo.run(&["complete", id]).status.success());
}

#[test]
fn a_failed_check_keeps_its_observed_exit_status() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'fails'\nargv = ['git', 'help', 'axiom-command-does-not-exist']\n",
    );
    let task = repo.ok(&[
        "build",
        "Check fixtures",
        "--criterion",
        "Check succeeds",
        "--plan",
        "Run it",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    let pending = parse(&repo.run(&["verify", id]));
    let digest = pending["config_digest"].as_str().unwrap();
    let result = repo.run(&["verify", id, "--approve-config", digest]);
    assert!(!result.status.success());
    let receipt = parse(&result);
    let check = &receipt["evidence"]["checks"][0];
    assert_eq!(check["status"], "failed");
    assert!(check["exit_code"].as_i64().unwrap() != 0);
}

#[test]
fn changed_configuration_requires_a_new_approval_digest() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    let task = repo.ok(&[
        "build",
        "Check fixtures",
        "--criterion",
        "Check succeeds",
        "--plan",
        "Run it",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    let pending = parse(&repo.run(&["verify", id]));
    let digest = pending["config_digest"].as_str().unwrap();
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'diff'\nargv = ['git', 'diff', '--check']\n",
    );
    let result = repo.run(&["verify", id, "--approve-config", digest]);
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("does not match current configuration")
    );
}

#[test]
fn verification_detects_an_unexpected_change_outside_task_scope() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'diff'\nargv = ['git', 'diff', '--check']\n",
    );
    let task = repo.ok(&[
        "build",
        "Update fixture",
        "--path",
        "./README.md",
        "--criterion",
        "Readme contains the text",
        "--plan",
        "Edit the readme",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    repo.write("README.md", "update\n");
    repo.write("unrelated.txt", "outside the recorded scope\n");
    let pending = parse(&repo.run(&["verify", id]));
    let digest = pending["config_digest"].as_str().unwrap();
    let result = repo.run(&["verify", id, "--approve-config", digest]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("unrelated.txt"));
    assert_eq!(
        repo.ok(&["review", id])["changed_paths"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn an_openapi_change_requires_an_api_compatibility_check() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'diff'\nargv = ['git', 'diff', '--check']\n",
    );
    let task = repo.ok(&[
        "build",
        "Add an optional field",
        "--path",
        "api/openapi.yaml",
        "--criterion",
        "Contract remains compatible",
        "--plan",
        "Run a comparison",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    let pending = parse(&repo.run(&["verify", id]));
    let digest = pending["config_digest"].as_str().unwrap();
    let result = repo.run(&["verify", id, "--approve-config", digest]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("ApiCompatibility gate"));
}

#[test]
fn gitignored_private_state_is_not_an_unexpected_source_change() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    let task = repo.ok(&["plan", "Review fixture"]);
    let id = task["task"]["id"].as_str().unwrap();
    repo.ok(&["checkpoint", id, "draft"]);
    let output = std::process::Command::new("git")
        .current_dir(repo.path())
        .args(["ls-files", "--others", "--exclude-standard"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let untracked = String::from_utf8(output.stdout).unwrap();
    assert!(untracked.contains(".devflow/config.toml"));
    assert!(!untracked.contains(".devflow/tasks/"));
    assert!(!untracked.contains(".devflow/checkpoints/"));
}

fn quality_fixture() -> (Repo, String, String) {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'diff'\ncategory = 'functionality'\nargv = ['git', 'diff', '--check']\n",
    );
    let task = repo.ok(&[
        "build",
        "Review documentation",
        "--path",
        "README.md",
        "--criterion",
        "Diff contains no whitespace errors",
        "--plan",
        "Inspect the README diff",
    ]);
    let id = task["task"]["id"].as_str().unwrap().to_owned();
    repo.ok(&["specify", &id, "--criterion-check", "1=diff"]);
    let digest = parse(&repo.run(&["verify", &id]))["config_digest"]
        .as_str()
        .unwrap()
        .to_owned();
    (repo, id, digest)
}

#[test]
fn partial_review_and_an_external_limitation_block_delivery() {
    let (repo, id, digest) = quality_fixture();
    let state = repo.ok(&["review", &id]);
    repo.write(".devflow/review.toml", "[aspects.security]\noutcome = 'blocked'\nnote = 'Credential review environment is unavailable'\n");
    let recorded = repo.ok(&[
        "review",
        &id,
        "--record",
        ".devflow/review.toml",
        "--snapshot",
        state["quality"]["snapshot"].as_str().unwrap(),
    ]);
    let blockers = recorded["quality"]["blockers"].to_string();
    assert!(blockers.contains("missing review aspect: functionality"));
    assert!(blockers.contains("Credential review environment is unavailable"));
    let verified = repo.ok(&["verify", &id, "--approve-config", &digest]);
    assert_eq!(verified["checks_passed"], true);
    assert_eq!(verified["delivery_ready"], false);
    assert!(!repo.run(&["complete", &id]).status.success());
}

#[test]
fn a_finding_must_be_resolved_and_reverified_without_erasing_its_history() {
    let (repo, id, digest) = quality_fixture();
    let finding = "\n[findings.spacing]\nsummary = 'README has unintended trailing whitespace'\nevidence = [{kind = 'source', location = 'README.md:1'}]\n";
    repo.write("README.md", "temporary bad whitespace \n");
    let open = repo.quality_review(&id, "diff", finding);
    assert!(open["quality"]["blockers"]
        .to_string()
        .contains("unresolved finding spacing"));
    let failed = repo.run(&["verify", &id, "--approve-config", &digest]);
    assert!(!failed.status.success());
    repo.write("README.md", "properly spaced\n");
    let revised = repo.ok(&["review", &id]);
    repo.write(".devflow/erase.toml", "[findings]\n");
    let erase = repo.run(&[
        "review",
        &id,
        "--record",
        ".devflow/erase.toml",
        "--snapshot",
        revised["quality"]["snapshot"].as_str().unwrap(),
    ]);
    assert!(!erase.status.success());
    assert!(String::from_utf8_lossy(&erase.stderr).contains("cannot be removed"));
    assert_eq!(
        repo.ok(&["verify", &id, "--approve-config", &digest])["delivery_ready"],
        false
    );

    let resolved = format!("{finding}[findings.spacing.resolution]\nnote = 'Removed trailing whitespace'\nevidence = [{{kind = 'source', location = 'README.md:1'}}]\nregression_check = 'diff'\n");
    repo.quality_review(&id, "diff", &resolved);
    let premature = repo.run(&["complete", &id]);
    assert!(String::from_utf8_lossy(&premature.stderr).contains("rerun verification"));
    assert_eq!(
        repo.ok(&["verify", &id, "--approve-config", &digest])["delivery_ready"],
        true
    );
    assert_eq!(repo.ok(&["complete", &id])["stage"], "complete");
}

#[test]
fn review_rejects_nonexistent_evidence_and_stale_snapshots() {
    let (repo, id, _) = quality_fixture();
    let before = repo.ok(&["review", &id]);
    repo.write(".devflow/review.toml", "[aspects.maintainability]\noutcome = 'checked'\nnote = 'Inspected the document'\nevidence = [{kind = 'source', location = 'README.md:9000'}]\n");
    let snapshot = before["quality"]["snapshot"].as_str().unwrap();
    let invalid = repo.run(&[
        "review",
        &id,
        "--record",
        ".devflow/review.toml",
        "--snapshot",
        snapshot,
    ]);
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("source line does not exist"));
    repo.write("README.md", "new snapshot\n");
    let stale = repo.run(&[
        "review",
        &id,
        "--record",
        ".devflow/review.toml",
        "--snapshot",
        snapshot,
    ]);
    assert!(String::from_utf8_lossy(&stale.stderr).contains("review snapshot is stale"));
}

#[test]
fn a_new_approval_digest_cannot_replace_a_baseline_check() {
    let (repo, id, _) = quality_fixture();
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'diff'\nargv = ['git', 'version']\n",
    );
    let digest = parse(&repo.run(&["verify", &id]))["config_digest"]
        .as_str()
        .unwrap()
        .to_owned();
    let weakened = repo.run(&["verify", &id, "--approve-config", &digest]);
    assert!(!weakened.status.success());
    assert!(String::from_utf8_lossy(&weakened.stderr)
        .contains("baseline check diff was removed or changed"));
}

#[test]
fn changes_to_tests_force_a_test_integrity_assessment() {
    let (repo, id, _) = quality_fixture();
    repo.write("tests/example.rs", "#[test] fn updated_test() {}\n");
    repo.ok(&["specify", &id, "--path", "README.md", "--path", "tests"]);
    let review = repo.quality_review(&id, "diff", "");
    assert!(review["quality"]["blockers"]
        .to_string()
        .contains("test_integrity is required"));
}

#[test]
fn a_general_command_cannot_stand_in_for_a_functionality_check() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'build only'\nargv = ['git', 'version']\n",
    );
    let task = repo.ok(&[
        "build",
        "Review documentation",
        "--criterion",
        "Has expected content",
        "--plan",
        "Check content",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    let review = repo.ok(&["review", id]);
    repo.write(".devflow/review.toml", "[aspects.functionality]\noutcome = 'checked'\nnote = 'General command ran'\nevidence = [{kind = 'check', name = 'build only'}]\n");
    let result = repo.run(&[
        "review",
        id,
        "--record",
        ".devflow/review.toml",
        "--snapshot",
        review["quality"]["snapshot"].as_str().unwrap(),
    ]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("configured functionality check"));
}

#[cfg(unix)]
#[test]
fn timed_out_checks_stop_child_processes_in_their_group() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(
        ".devflow/slow.sh",
        "(sleep 2; touch .devflow/escaped) &\nwait\n",
    );
    repo.write(
        ".devflow/config.toml",
        "[[checks]]\nname = 'slow'\nargv = ['/bin/sh', '.devflow/slow.sh']\ntimeout_seconds = 1\n",
    );
    let task = repo.ok(&[
        "build",
        "Check timeout",
        "--criterion",
        "Check finishes",
        "--plan",
        "Run the slow check",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    let pending = parse(&repo.run(&["verify", id]));
    let digest = pending["config_digest"].as_str().unwrap();
    let verification = repo.run(&["verify", id, "--approve-config", digest]);
    assert!(!verification.status.success());
    assert_eq!(
        parse(&verification)["evidence"]["checks"][0]["status"],
        "timed_out"
    );
    std::thread::sleep(std::time::Duration::from_millis(1300));
    assert!(!repo.path().join(".devflow/escaped").exists());
}

#[test]
fn risk_policy_prevents_marking_required_security_review_inapplicable() {
    let repo = Repo::new();
    repo.ok(&["init"]);
    repo.write(".devflow/config.toml",
        "[[checks]]\nname = 'behavior'\ncategory = 'functionality'\nargv = ['git', 'diff', '--check']\n\n[[checks]]\nname = 'security'\ncategory = 'security'\nargv = ['git', 'diff', '--check']\n");
    let task = repo.ok(&[
        "build",
        "Review access control",
        "--path",
        "README.md",
        "--criterion",
        "No whitespace errors in documented access rules",
        "--plan",
        "Inspect and verify the documented rules",
    ]);
    let id = task["task"]["id"].as_str().unwrap();
    let task = repo.ok(&["specify", id, "--criterion-check", "1=behavior"]);
    repo.ok(&["approve-risk", id, task["task_digest"].as_str().unwrap()]);
    let report = repo.quality_review(id, "behavior", "");
    assert!(report["quality"]["blockers"]
        .to_string()
        .contains("security is required"));
    let digest = parse(&repo.run(&["verify", id]))["config_digest"]
        .as_str()
        .unwrap()
        .to_owned();
    let result = repo.ok(&["verify", id, "--approve-config", &digest]);
    assert_eq!(result["checks_passed"], true);
    assert_eq!(result["delivery_ready"], false);
    assert!(!repo.run(&["complete", id]).status.success());
}

#[test]
fn review_and_completion_share_the_task_mutation_lock() {
    let (repo, id, _) = quality_fixture();
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(
            repo.path()
                .join(".devflow/tasks")
                .join(&id)
                .join("task.lock"),
        )
        .unwrap();
    lock.lock().unwrap();
    for command in ["review", "complete"] {
        let blocked = repo.run(&[command, &id]);
        assert!(!blocked.status.success());
        assert!(String::from_utf8_lossy(&blocked.stderr).contains("could not lock task"));
    }
    drop(lock);
    assert_eq!(
        repo.ok(&["review", &id])["quality"]["review_current"],
        false
    );
}
