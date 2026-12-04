use crate::{
    project::{atomic_write, Project},
    task::Task,
};
use anyhow::Result;
use std::path::PathBuf;

pub fn export(project: &Project, task: &Task) -> Result<PathBuf> {
    let path = project.state.join("specs").join(format!("{}.md", task.id));
    let mut document = format!(
        "# {}\n\n{}\n\nRevision: {}\n\n",
        task.id, task.summary, task.base_revision
    );
    document.push_str("## Scope\n\n");
    for item in &task.scope {
        document.push_str(&format!("- {item}\n"));
    }
    document.push_str("\n## Acceptance criteria\n\n");
    for (index, criterion) in task.criteria.iter().enumerate() {
        document.push_str(&format!("{}. {criterion}\n", index + 1));
    }
    if let Some(plan) = &task.plan {
        document.push_str(&format!("\n## Plan\n\n{plan}\n"));
    }
    atomic_write(&path, document.as_bytes())?;
    Ok(path)
}
