use crate::{
    approval,
    policy::{self, Mode},
    project::{atomic_write, digest, ensure_real_path, CheckCategory, Project},
    quality,
    task::Task,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Passed,
    Failed,
    Unavailable,
    TimedOut,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct CheckResult {
    name: String,
    status: Status,
    exit_code: Option<i32>,
    duration_ms: u64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Evidence {
    pub schema_version: u32,
    pub task_id: String,
    pub task_digest: String,
    pub config_digest: String,
    #[serde(default)]
    pub review_digest: Option<String>,
    #[serde(default)]
    pub revision: String,
    pub worktree_digest: String,
    pub started_at: u64,
    pub finished_at: u64,
    pub checks: Vec<CheckResult>,
}

impl Evidence {
    pub fn acceptance_verified(&self, task: &Task) -> bool {
        self.passed()
            && !task.criteria.is_empty()
            && (1..=task.criteria.len()).all(|index| {
                task.criterion_checks.get(&index).is_some_and(|name| {
                    self.checks
                        .iter()
                        .any(|check| &check.name == name && check.passed())
                })
            })
    }

    pub fn check_passed(&self, name: &str) -> bool {
        self.checks
            .iter()
            .any(|check| check.name == name && check.passed())
    }

    pub fn passed(&self) -> bool {
        !self.checks.is_empty() && self.checks.iter().all(CheckResult::passed)
    }
}

impl CheckResult {
    fn passed(&self) -> bool {
        matches!(self.status, Status::Passed) && self.exit_code == Some(0)
    }
}

pub fn changed_files(project: &Project, base: &str) -> Result<Vec<PathBuf>> {
    ensure!(
        matches!(base.len(), 40 | 64) && base.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "invalid base revision"
    );
    let tracked = project.git(&["diff", "--name-only", "-z", "--no-renames", base, "--"])?;
    let untracked = project.git(&["ls-files", "-z", "--others", "--exclude-standard"])?;
    let mut paths = Vec::new();
    for output in [tracked, untracked] {
        for path in String::from_utf8(output.stdout)?.split_terminator('\0') {
            if !path.starts_with(".devflow/") {
                paths.push(PathBuf::from(path));
            }
        }
    }
    paths.sort();
    paths.dedup();
    Ok(paths)
}

fn scope_matches(path: &Path, scope: &str) -> bool {
    scope == "." || path.starts_with(Path::new(scope))
}

pub fn validate_scope(project: &Project, task: &Task) -> Result<Vec<CheckCategory>> {
    let changed = changed_files(project, &task.base_revision)?;
    let changed_strings = changed
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let route = policy::route(
        task.kind,
        &task.summary,
        &changed_strings,
        Some(task.route.mode),
    );
    ensure!(
        route.mode != Mode::Deep || task.route.mode == Mode::Deep,
        "worktree has high-risk changes; update the task scope and obtain human review"
    );
    let outside = changed
        .iter()
        .filter(|path| !task.scope.iter().any(|scope| scope_matches(path, scope)))
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>();
    ensure!(
        outside.is_empty(),
        "changes outside recorded scope: {}",
        outside.join(", ")
    );
    if task.route.mode == Mode::Deep {
        ensure!(route.required_checks.iter().all(|category| task.route.required_checks.contains(category)),
            "the diff introduces an unapproved engineering gate; update the task with the affected paths");
    }
    let mut required = task.route.required_checks.clone();
    for category in route.required_checks {
        if !required.contains(&category) {
            required.push(category);
        }
    }
    Ok(required)
}

pub fn fingerprint(project: &Project) -> Result<String> {
    let mut manifest = Sha256::new();
    manifest.update(project.head()?.as_bytes());
    for path in project.files()? {
        let absolute = project.root.join(&path);
        let mut file_hash = Sha256::new();
        let kind;
        match fs::symlink_metadata(&absolute) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                kind = b'L';
                file_hash.update(fs::read_link(&absolute)?.as_os_str().as_encoded_bytes());
            }
            Ok(metadata) if metadata.is_file() => {
                kind = b'F';
                ensure_real_path(&absolute)?;
                let mut file = File::open(&absolute)?;
                let mut buffer = [0; 16 * 1024];
                loop {
                    let read = file.read(&mut buffer)?;
                    if read == 0 {
                        break;
                    }
                    file_hash.update(&buffer[..read]);
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    file_hash.update(metadata.permissions().mode().to_be_bytes());
                }
            }
            Ok(_) => anyhow::bail!("cannot fingerprint non-file path {}", path.display()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => kind = b'D',
            Err(error) => return Err(error.into()),
        }
        let name = path.as_os_str().as_encoded_bytes();
        manifest.update((name.len() as u64).to_be_bytes());
        manifest.update(name);
        manifest.update([kind]);
        manifest.update(file_hash.finalize());
    }
    Ok(format!("{:x}", manifest.finalize()))
}

fn evidence_path(project: &Project, task: &Task) -> PathBuf {
    project
        .state
        .join("evidence")
        .join(format!("{}.json", task.id))
}

#[derive(Debug)]
pub struct StaleEvidence;

impl std::fmt::Display for StaleEvidence {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("verification evidence is stale")
    }
}

impl std::error::Error for StaleEvidence {}

pub fn inspect(project: &Project, task: &Task) -> Result<Option<Evidence>> {
    let path = evidence_path(project, task);
    ensure_real_path(&path)?;
    let evidence: Evidence = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let (config, config_digest) = project.config()?;
    task.preserve_checks(&config)?;
    let approved_risk = task.route.mode == Mode::Deep && approval::matches(project, task)?;
    if task.stage_with_approval(approved_risk) != "implement"
        || evidence.schema_version != 2
        || evidence.task_id != task.id
        || evidence.task_digest != task.digest()?
        || evidence.config_digest != config_digest
        || evidence.revision != project.head()?
        || evidence.worktree_digest != fingerprint(project)?
    {
        return Err(StaleEvidence.into());
    }
    ensure!(
        evidence.checks.is_empty()
            || evidence
                .checks
                .iter()
                .map(|check| &check.name)
                .eq(config.checks.iter().map(|check| &check.name)),
        "verification receipt does not cover the configured checks"
    );
    Ok(Some(evidence))
}

#[derive(Serialize)]
pub struct Stats {
    checks: usize,
    passed: usize,
    total_duration_ms: u64,
}

pub fn stats(project: &Project, task: &Task) -> Result<Option<Stats>> {
    Ok(inspect(project, task)?.map(|evidence| Stats {
        checks: evidence.checks.len(),
        passed: evidence
            .checks
            .iter()
            .filter(|check| check.passed())
            .count(),
        total_duration_ms: evidence.checks.iter().fold(0_u64, |total, check| {
            total.saturating_add(check.duration_ms)
        }),
    }))
}

pub fn run(project: &Project, task: &Task, approved: &str) -> Result<Evidence> {
    let approved_risk = task.route.mode == Mode::Deep && approval::matches(project, task)?;
    ensure!(
        task.stage_with_approval(approved_risk) == "implement",
        "task must reach implementation before verification"
    );
    let worktree_digest = fingerprint(project)?;
    let required = validate_scope(project, task)?;
    let (config, config_digest) = project.config()?;
    ensure!(
        config_digest == approved,
        "approval does not match current configuration digest"
    );
    task.preserve_checks(&config)?;
    ensure!(
        !config.checks.is_empty(),
        "no verification checks configured"
    );
    for category in required {
        ensure!(
            config.checks.iter().any(|check| check.category == category),
            "no verification command is configured for the {category:?} gate"
        );
    }
    let revision = project.head()?;
    let task_digest = task.digest()?;
    let started_at = epoch()?;
    let review_digest = quality::review_digest(project, task)?;
    // An attempted rerun supersedes an earlier receipt even if the process is interrupted.
    let path = evidence_path(project, task);
    let unavailable = Evidence {
        schema_version: 2,
        task_id: task.id.clone(),
        task_digest: task_digest.clone(),
        config_digest: config_digest.clone(),
        review_digest: review_digest.clone(),
        revision: revision.clone(),
        worktree_digest: worktree_digest.clone(),
        started_at,
        finished_at: started_at,
        checks: Vec::new(),
    };
    atomic_write(&path, &serde_json::to_vec_pretty(&unavailable)?)?;
    let mut checks = Vec::new();
    for check in config.checks {
        let start = Instant::now();
        let mut command = Command::new(&check.argv[0]);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let result = command
            .args(&check.argv[1..])
            .current_dir(&project.root)
            .env_clear()
            .envs(std::env::var_os("PATH").map(|path| ("PATH", path)))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let (status, exit_code) = match result {
            Ok(child) => wait_for_check(child, Duration::from_secs(check.timeout_seconds)),
            Err(_) => (Status::Unavailable, None),
        };
        checks.push(CheckResult {
            name: check.name,
            status,
            exit_code,
            duration_ms: start.elapsed().as_millis().try_into()?,
        });
    }
    let config_after = fs::read(project.state.join("config.toml"))?;
    ensure!(
        task_digest == Task::load(project, &task.id)?.digest()?
            && worktree_digest == fingerprint(project)?
            && config_digest == digest(&config_after)
            && review_digest == quality::review_digest(project, task)?,
        "task, worktree, configuration, or review changed while checks ran"
    );
    let evidence = Evidence {
        schema_version: 2,
        task_id: task.id.clone(),
        task_digest,
        config_digest,
        review_digest,
        revision,
        worktree_digest,
        started_at,
        finished_at: epoch()?,
        checks,
    };
    atomic_write(&path, &serde_json::to_vec_pretty(&evidence)?)?;
    Ok(evidence)
}

fn wait_for_check(mut child: Child, timeout: Duration) -> (Status, Option<i32>) {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(exit)) if exit.success() => return (Status::Passed, exit.code()),
            Ok(Some(exit)) => return (Status::Failed, exit.code()),
            Ok(None) if started.elapsed() < timeout => {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            Ok(None) => {
                stop_timed_out_check(&mut child);
                return (Status::TimedOut, None);
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return (Status::Unavailable, None);
            }
        }
    }
}

fn stop_timed_out_check(child: &mut Child) {
    #[cfg(unix)]
    if let Ok(group) = libc::pid_t::try_from(child.id()) {
        // This child was started as its own process group and is still unreaped.
        unsafe { libc::killpg(group, libc::SIGKILL) };
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn epoch() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
