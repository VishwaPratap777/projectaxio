use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::NamedTempFile;

pub const CONFIG_TEMPLATE: &str = "# Verification commands are configured locally.\nchecks = []\n";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub checks: Vec<Check>,
    #[serde(default)]
    pub context_exclude: Vec<PathBuf>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub name: String,
    pub argv: Vec<String>,
    #[serde(default = "default_timeout_seconds")]
    pub timeout_seconds: u64,
    #[serde(default)]
    pub category: CheckCategory,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckCategory {
    #[default]
    General,
    Functionality,
    ApiCompatibility,
    Migration,
    Rollback,
    Security,
}

fn default_timeout_seconds() -> u64 {
    120
}

pub struct Project {
    pub root: PathBuf,
    pub state: PathBuf,
}

impl Project {
    pub fn discover() -> Result<Self> {
        let output = Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .output()?;
        anyhow::ensure!(output.status.success(), "run Axiom inside a Git worktree");
        let raw = String::from_utf8(output.stdout)?;
        let root = PathBuf::from(raw.strip_suffix('\n').unwrap_or(&raw));
        let state = root.join(".devflow");
        ensure_real_path(&state)?;
        Ok(Self { root, state })
    }

    pub fn init(&self) -> Result<()> {
        fs::create_dir_all(&self.state)?;
        write_new(&self.state.join("config.toml"), CONFIG_TEMPLATE.as_bytes())?;
        write_new(
            &self.state.join(".gitignore"),
            b"/tasks/\n/evidence/\n/checkpoints/\n/index/\n",
        )?;
        Ok(())
    }

    pub fn config(&self) -> Result<(Config, String)> {
        let path = self.state.join("config.toml");
        ensure_real_path(&path)?;
        let raw = fs::read_to_string(path).context("read configuration; run axiom init first")?;
        let config: Config = toml::from_str(&raw)?;
        let mut names = std::collections::HashSet::new();
        for check in &config.checks {
            anyhow::ensure!(!check.name.trim().is_empty(), "check name is empty");
            anyhow::ensure!(
                names.insert(&check.name),
                "duplicate check name: {}",
                check.name
            );
            anyhow::ensure!(
                (1..=3600).contains(&check.timeout_seconds),
                "check timeout must be between 1 and 3600 seconds"
            );
            anyhow::ensure!(
                check
                    .argv
                    .first()
                    .is_some_and(|program| !program.trim().is_empty()),
                "check {} has no executable",
                check.name
            );
        }
        Ok((config, digest(raw.as_bytes())))
    }

    pub fn git(&self, arguments: &[&str]) -> Result<Output> {
        let output = Command::new("git")
            .current_dir(&self.root)
            .args(arguments)
            .output()?;
        if !output.status.success() {
            bail!(
                "git {} failed: {}",
                arguments.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(output)
    }

    pub fn head(&self) -> Result<String> {
        let output = self
            .git(&["rev-parse", "--verify", "HEAD"])
            .context("create an initial Git commit before opening a task")?;
        Ok(String::from_utf8(output.stdout)?.trim().into())
    }

    pub fn files(&self) -> Result<Vec<PathBuf>> {
        let output = self.git(&[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])?;
        let mut paths = String::from_utf8(output.stdout)?
            .split_terminator('\0')
            .filter(|path| !path.starts_with(".devflow/"))
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

pub fn ensure_real_path(path: &Path) -> Result<()> {
    for component in path.ancestors() {
        if let Ok(metadata) = component.symlink_metadata() {
            anyhow::ensure!(
                !metadata.file_type().is_symlink(),
                "refusing symbolic link: {}",
                component.display()
            );
        }
    }
    Ok(())
}

pub fn atomic_write(path: &Path, content: &[u8]) -> Result<()> {
    let parent = path.parent().context("path has no parent")?;
    ensure_real_path(path)?;
    fs::create_dir_all(parent)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    temporary.write_all(content)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path)?;
    Ok(())
}

pub fn write_new(path: &Path, content: &[u8]) -> Result<bool> {
    let parent = path.parent().context("path has no parent")?;
    ensure_real_path(path)?;
    fs::create_dir_all(parent)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    temporary.write_all(content)?;
    match temporary.persist_noclobber(path) {
        Ok(_) => Ok(true),
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(error.into()),
    }
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
