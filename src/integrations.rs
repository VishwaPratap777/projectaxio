use crate::project::{atomic_write, digest, ensure_real_path, write_new, Project};
use anyhow::{ensure, Result};
use clap::ValueEnum;
use std::{fs, path::PathBuf};

const SKILL: &str = include_str!("../assets/SKILL.md");
const PREVIOUS_SKILL_DIGEST: &str =
    "c21b48e825abdc0f3b3f88323685840537bb469c3931560e1942478eb9297654";

fn can_upgrade(content: &str) -> bool {
    digest(content.as_bytes()) == PREVIOUS_SKILL_DIGEST
}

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
            let existing = fs::read_to_string(&absolute)?;
            ensure!(
                existing == SKILL || can_upgrade(&existing),
                "existing skill differs: {}",
                path.display()
            );
        }
    }
    for path in &paths {
        let absolute = project.root.join(path);
        if !write_new(&absolute, SKILL.as_bytes())? {
            ensure_real_path(&absolute)?;
            let existing = fs::read_to_string(&absolute)?;
            if can_upgrade(&existing) {
                atomic_write(&absolute, SKILL.as_bytes())?;
            } else {
                ensure!(
                    existing == SKILL,
                    "existing skill differs: {}",
                    path.display()
                );
            }
        }
    }
    Ok(paths)
}
