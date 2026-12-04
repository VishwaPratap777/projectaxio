use crate::{
    policy::{self, Kind, Mode, Route},
    project::{atomic_write, digest, ensure_real_path, Config, Project},
    quality::Anchor,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
};

#[derive(Debug, Deserialize, Serialize)]
pub struct Task {
    pub version: u32,
    pub id: String,
    pub kind: Kind,
    pub summary: String,
    pub base_revision: String,
    pub scope: Vec<String>,
    pub criteria: Vec<String>,
    pub plan: Option<String>,
    pub root_cause: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_cause_evidence: Option<Anchor>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    baseline_checks: BTreeMap<String, String>,
    #[serde(default)]
    pub criterion_checks: BTreeMap<usize, String>,
    pub route: Route,
}

impl Task {
    pub fn create(
        project: &Project,
        kind: Kind,
        summary: String,
        scope: Vec<String>,
        criteria: Vec<String>,
        plan: Option<String>,
        mode: Option<Mode>,
    ) -> Result<Self> {
        ensure!(!summary.trim().is_empty(), "task summary is empty");
        let directory = project.state.join("tasks");
        ensure_real_path(&directory)?;
        fs::create_dir_all(&directory)?;
        let temporary = tempfile::Builder::new()
            .prefix("task-")
            .tempdir_in(&directory)?;
        let id = temporary
            .path()
            .file_name()
            .context("missing task id")?
            .to_string_lossy()
            .into_owned();
        let task = Self {
            version: 1,
            id,
            kind,
            route: policy::route(kind, &summary, &scope, mode),
            summary,
            base_revision: project.head()?,
            scope,
            criteria,
            plan,
            root_cause: None,
            root_cause_evidence: None,
            baseline_checks: check_digests(&project.config()?.0)?,
            criterion_checks: BTreeMap::new(),
        };
        task.save(project)?;
        let _ = temporary.keep();
        Ok(task)
    }

    fn validate_id(id: &str) -> Result<()> {
        ensure!(
            id.starts_with("task-")
                && id.len() > 5
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'),
            "invalid task ID"
        );
        Ok(())
    }

    pub fn lock(project: &Project, id: &str) -> Result<File> {
        Self::validate_id(id)?;
        let path = project.state.join("tasks").join(id).join("task.lock");
        ensure_real_path(&path)?;
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        lock.try_lock()
            .map_err(|error| anyhow::anyhow!("could not lock task {id}: {error}"))?;
        Ok(lock)
    }

    pub fn load(project: &Project, id: &str) -> Result<Self> {
        Self::validate_id(id)?;
        let path = project.state.join("tasks").join(id).join("task.json");
        ensure_real_path(&path)?;
        let task: Self =
            serde_json::from_slice(&fs::read(&path).with_context(|| format!("read task {id}"))?)?;
        ensure!(
            task.version == 1 && task.id == id,
            "task does not match current schema or ID"
        );
        Ok(task)
    }

    pub fn save(&self, project: &Project) -> Result<()> {
        atomic_write(
            &project.state.join("tasks").join(&self.id).join("task.json"),
            &serde_json::to_vec_pretty(self)?,
        )
    }

    pub fn next_stage(&self) -> &'static str {
        self.stage_with_approval(false)
    }

    pub fn stage_with_approval(&self, approved: bool) -> &'static str {
        if self.criteria.is_empty() {
            "specify"
        } else if self.route.mode != Mode::Fast
            && self.plan.as_deref().unwrap_or("").trim().is_empty()
        {
            "plan"
        } else if self.kind == Kind::Bug
            && (self.root_cause.is_none() || self.root_cause_evidence.is_none())
        {
            "debug"
        } else if self.route.mode == Mode::Deep && !approved {
            "human_review"
        } else if self.kind == Kind::Plan {
            "plan_ready"
        } else {
            "implement"
        }
    }

    pub fn preserve_checks(&self, config: &Config) -> Result<()> {
        let current = check_digests(config)?;
        for (name, digest) in &self.baseline_checks {
            ensure!(current.get(name) == Some(digest), "baseline check {name} was removed or changed; restore it and add any new checks separately");
        }
        Ok(())
    }

    pub fn digest(&self) -> Result<String> {
        Ok(digest(&serde_json::to_vec(self)?))
    }
}

fn check_digests(config: &Config) -> Result<BTreeMap<String, String>> {
    config
        .checks
        .iter()
        .map(|check| {
            Ok((
                check.name.clone(),
                digest(&serde_json::to_vec(&(&check.argv, check.category))?),
            ))
        })
        .collect()
}
