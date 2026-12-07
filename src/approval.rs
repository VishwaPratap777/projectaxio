use crate::{
    policy::Mode,
    project::{atomic_write, ensure_real_path, Project},
    task::Task,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::PathBuf};

#[derive(Deserialize, Serialize)]
struct Receipt {
    task_digest: String,
}

fn path(project: &Project, task: &Task) -> PathBuf {
    project
        .state
        .join("tasks")
        .join(&task.id)
        .join("approval.json")
}

pub fn record(project: &Project, task: &Task, reviewed_digest: String) -> Result<()> {
    ensure!(
        task.route.mode == Mode::Deep,
        "task does not require risk approval"
    );
    ensure!(
        task.next_stage() == "human_review",
        "complete the specification and plan before approval"
    );
    ensure!(
        !task.scope.is_empty() && !task.scope.iter().any(|item| item == "."),
        "high-risk task approval requires explicit path scope"
    );
    ensure!(
        task.digest()? == reviewed_digest,
        "approval does not match the current plan and scope"
    );
    let receipt = Receipt {
    let receipt = Receipt {
        task_digest: reviewed_digest,
    };
    atomic_write(&path(project, task), &serde_json::to_vec_pretty(&receipt)?)
    atomic_write(&path(project, task), &serde_json::to_vec_pretty(&receipt)?)
}

pub fn matches(project: &Project, task: &Task) -> Result<bool> {
    let approval = path(project, task);
    ensure_real_path(&approval)?;
    match fs::read(approval) {
        Ok(bytes) => {
            let receipt: Receipt = serde_json::from_slice(&bytes)?;
            let receipt: Receipt = serde_json::from_slice(&bytes)?;
            Ok(receipt.task_digest == task.digest()?)
            Ok(receipt.task_digest == task.digest()?)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}
