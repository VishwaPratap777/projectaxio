use crate::{
    project::{atomic_write, ensure_real_path, Project},
    task::Task,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Deserialize, Serialize)]
pub struct Checkpoint {
    pub schema_version: u32,
    pub revision: String,
    pub task: Task,
}

pub fn save(project: &Project, task: Task, label: &str) -> Result<Checkpoint> {
    let target = path(project, &task.id, label)?;
    let checkpoint = Checkpoint {
        schema_version: 1,
        revision: project.head()?,
        task,
    };
    atomic_write(&target, &serde_json::to_vec_pretty(&checkpoint)?)?;
    Ok(checkpoint)
}

pub fn load(project: &Project, task: &Task, label: &str) -> Result<Checkpoint> {
    let target = path(project, &task.id, label)?;
    ensure_real_path(&target)?;
    let checkpoint: Checkpoint = serde_json::from_slice(&fs::read(target)?)?;
    ensure!(
        checkpoint.schema_version == 1
            && checkpoint.task.version == task.version
            && checkpoint.task.id == task.id
            && checkpoint.task.base_revision == task.base_revision,
        "checkpoint does not belong to the current task revision line"
    );
    Ok(checkpoint)
}

fn path(project: &Project, id: &str, label: &str) -> Result<PathBuf> {
    ensure!(
        (1..=64).contains(&label.len())
            && label
                .bytes()
                .all(|byte| { byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_') }),
        "checkpoint label must contain only letters, digits, dashes, or underscores"
    );
    Ok(project
        .state
        .join("checkpoints")
        .join(id)
        .join(format!("{label}.json")))
}
