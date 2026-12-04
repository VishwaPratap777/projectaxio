use crate::project::{ensure_real_path, write_new, Project};
use anyhow::{ensure, Result};
use clap::ValueEnum;
use std::{fs, path::PathBuf};

const SKILL: &str = include_str!("../assets/SKILL.md");

#[derive(Clone, Copy, ValueEnum)]
pub enum Host {
    Codex,
    Claude,
    Both,
}

pub fn install(project: &Project, host: Host) -> Result<Vec<PathBuf>> {
    let directories: &[&str] = match host {
        Host::Codex => &[".agents"],
        Host::Claude => &[".claude"],
        Host::Both => &[".agents", ".claude"],
    };
    let paths = directories
        .iter()
        .map(|directory| PathBuf::from(directory).join("skills/axiom/SKILL.md"))
        .collect::<Vec<_>>();
    for path in &paths {
        let absolute = project.root.join(path);
        ensure_real_path(&absolute)?;
        if absolute.exists() {
            ensure!(
                fs::read_to_string(&absolute)? == SKILL,
                "existing skill differs: {}",
                path.display()
            );
        }
    }
    for path in &paths {
        let absolute = project.root.join(path);
        if !write_new(&absolute, SKILL.as_bytes())? {
            ensure_real_path(&absolute)?;
            ensure!(
                fs::read_to_string(&absolute)? == SKILL,
                "existing skill differs: {}",
                path.display()
            );
        }
    }
    Ok(paths)
}
