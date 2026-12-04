use crate::project::{ensure_real_path, Project};
use anyhow::{ensure, Result};
use serde::Serialize;
use std::{fs, io::Read, path::PathBuf};

const MAX_FILE_BYTES: u64 = 256 * 1024;

#[derive(Serialize)]
pub struct Match {
    pub path: PathBuf,
    pub line: usize,
    pub text: String,
}

pub fn search(project: &Project, query: &str, budget: usize) -> Result<Vec<Match>> {
    ensure!(!query.trim().is_empty(), "search query is empty");
    ensure!((1..=20_000).contains(&budget), "byte budget must be between 1 and 20000");
    let excluded = if project.state.join("config.toml").exists() {
        project.config()?.0.context_exclude
    } else {
        Vec::new()
    };
    let query = query.to_lowercase();
    let mut matches = Vec::new();
    let mut remaining = budget;
    for path in project.files()? {
        if sensitive(&path) || excluded.iter().any(|prefix| path.starts_with(prefix)) {
            continue;
        }
        let absolute = project.root.join(&path);
        if ensure_real_path(&absolute).is_err() || !absolute.is_file() {
            continue;
        }
        let file = fs::File::open(absolute)?;
        if file.metadata()?.len() > MAX_FILE_BYTES {
            continue;
        }
        let mut bytes = Vec::new();
        file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_FILE_BYTES || bytes.contains(&0) {
            continue;
        }
        let Ok(content) = String::from_utf8(bytes) else {
            continue;
        };
        for (index, text) in content.lines().enumerate() {
            if !text.to_lowercase().contains(&query) {
                continue;
            }
            let item = Match { path: path.clone(), line: index + 1, text: text.chars().take(300).collect() };
            let size = serde_json::to_vec(&item)?.len() + 1;
            if size > remaining {
                return Ok(matches);
            }
            remaining -= size;
            matches.push(item);
        }
    }
    Ok(matches)
}

fn sensitive(path: &std::path::Path) -> bool {
    path.components().any(|part| {
        let part = part.as_os_str().to_string_lossy().to_lowercase();
        part == ".env" || part.starts_with(".env.") ||
            matches!(part.as_str(), ".aws" | ".ssh" | ".git" | ".npmrc" | "credentials") ||
            [".pem", ".key", ".p12", ".pfx"].iter().any(|suffix| part.ends_with(suffix))
    })
}
