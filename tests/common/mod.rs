use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::TempDir;

pub struct Repo {
    directory: TempDir,
}

impl Repo {
    pub fn new() -> Self {
        let repo = Self {
            directory: tempfile::tempdir().unwrap(),
        };
        repo.git(&["init", "-b", "main"]);
        repo.git(&["config", "user.name", "Axiom Tests"]);
        repo.git(&["config", "user.email", "axiom-tests@example.invalid"]);
        repo.write("README.md", "fixture search term\n");
        repo.git(&["add", "."]);
        repo.git(&["-c", "commit.gpgsign=false", "commit", "-m", "fixture"]);
        repo
    }

    pub fn path(&self) -> &Path {
        self.directory.path()
    }

    pub fn write(&self, relative: &str, content: &str) {
        let path = self.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn git(&self, args: &[&str]) {
        let output = Command::new("git")
            .current_dir(self.path())
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    pub fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_axiom"))
            .current_dir(self.path())
            .args(args)
            .output()
            .unwrap()
    }

    pub fn ok(&self, args: &[&str]) -> Value {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        parse(&output)
    }
}

pub fn parse(output: &Output) -> Value {
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["version"], 1);
    envelope["result"].clone()
}

impl Repo {
    pub fn quality_review(&self, id: &str, check: &str, extra: &str) -> Value {
        let review = self.ok(&["review", id]);
        let mut report = String::new();
        for aspect in review["required_review_aspects"].as_array().unwrap() {
            let aspect = aspect.as_str().unwrap();
            report.push_str(&format!("[aspects.{aspect}]\n"));
            if aspect == "functionality" {
                report.push_str(&format!(
                    "outcome = 'checked'\nnote = 'Observed the configured fixture check'\nevidence = [{{kind = 'check', name = '{check}'}}]\n"
                ));
            } else {
                report.push_str("outcome = 'not_applicable'\nnote = 'The fixture only changes text in the README'\n");
            }
        }
        report.push_str(extra);
        self.write(".devflow/quality.toml", &report);
        self.ok(&[
            "review",
            id,
            "--record",
            ".devflow/quality.toml",
            "--snapshot",
            review["quality"]["snapshot"].as_str().unwrap(),
        ])
    }
}
