use crate::{
    project::{atomic_write, digest, ensure_real_path, Project},
    quality,
    task::Task,
    verify,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::PathBuf};

#[derive(Deserialize, Serialize)]
pub struct Delivery {
    pub task_id: String,
    pub task_digest: String,
    pub verification_digest: String,
}

fn path(project: &Project, task: &Task) -> PathBuf {
    project
        .state
        .join("tasks")
        .join(&task.id)
        .join("delivery.json")
}

pub fn ready(project: &Project, task: &Task, evidence: &verify::Evidence) -> Result<bool> {
    if !evidence.acceptance_verified(task) {
        return Ok(false);
    }
    let coverage = quality::coverage(
        project,
        task,
        Some(evidence),
        &verify::validate_scope(project, task)?,
    )?;
    Ok(coverage.blockers.is_empty())
}

pub fn record(project: &Project, task: &Task) -> Result<Delivery> {
    let evidence =
        verify::inspect(project, task)?.context("run verification before completing the task")?;
    ensure!(
        evidence.acceptance_verified(task),
        "each criterion needs a current passing check"
    );
    let coverage = quality::coverage(
        project,
        task,
        Some(&evidence),
        &verify::validate_scope(project, task)?,
    )?;
    ensure!(
        coverage.blockers.is_empty(),
        "delivery blocked: {}",
        coverage.blockers.join("; ")
    );
    let delivery = Delivery {
        task_id: task.id.clone(),
        task_digest: task.digest()?,
        verification_digest: digest(&serde_json::to_vec(&evidence)?),
    };
    atomic_write(&path(project, task), &serde_json::to_vec_pretty(&delivery)?)?;
    Ok(delivery)
}

pub fn current(project: &Project, task: &Task) -> Result<bool> {
    let record = path(project, task);
    ensure_real_path(&record)?;
    let delivery: Delivery = match fs::read(record) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    if delivery.task_id != task.id || delivery.task_digest != task.digest()? {
        return Ok(false);
    }
    let evidence = match verify::inspect(project, task) {
        Ok(Some(evidence)) => evidence,
        Ok(None) => return Ok(false),
        Err(error) if error.is::<verify::StaleEvidence>() => return Ok(false),
        Err(error) => return Err(error),
    };
    Ok(
        delivery.verification_digest == digest(&serde_json::to_vec(&evidence)?)
            && ready(project, task, &evidence)?,
    )
}
