use crate::{
    project::{atomic_write, ensure_real_path, Project},
    task::Task,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::PathBuf};

#[derive(Default, Deserialize, Serialize)]
pub struct Usage {
    pub context_requests: u64,
    pub estimated_context_tokens: u64,
    pub context_payload_bytes: u64,
    pub provider_totals: Option<Tokens>,
}

#[derive(Deserialize, Serialize)]
pub struct Tokens {
    pub provider: String,
    pub input: u64,
    pub output: u64,
    pub cached_input: u64,
}

fn path(project: &Project, task: &Task) -> PathBuf {
    project
        .state
        .join("tasks")
        .join(&task.id)
        .join("usage.json")
}

pub fn read(project: &Project, task: &Task) -> Result<Usage> {
    let target = path(project, task);
    ensure_real_path(&target)?;
    match fs::read(target) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Usage::default()),
        Err(error) => Err(error.into()),
    }
}

pub fn record_context(project: &Project, task: &Task, bytes: usize) -> Result<()> {
    let mut current = read(project, task)?;
    let bytes = u64::try_from(bytes)?;
    current.context_requests = current.context_requests.saturating_add(1);
    current.context_payload_bytes = current.context_payload_bytes.saturating_add(bytes);
    current.estimated_context_tokens = current
        .estimated_context_tokens
        .saturating_add(bytes.div_ceil(4));
    atomic_write(&path(project, task), &serde_json::to_vec_pretty(&current)?)
}

pub fn set_provider_totals(project: &Project, task: &Task, tokens: Tokens) -> Result<()> {
    ensure!(
        tokens.cached_input <= tokens.input,
        "cached input cannot exceed total input"
    );
    ensure!(
        matches!(tokens.provider.as_str(), "codex" | "claude-code"),
        "unrecognized provider"
    );
    let mut current = read(project, task)?;
    current.provider_totals = Some(tokens);
    atomic_write(&path(project, task), &serde_json::to_vec_pretty(&current)?)
}
