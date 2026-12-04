use crate::project::{ensure_real_path, Project};
use anyhow::{ensure, Result};
use serde::Serialize;
use std::{collections::HashSet, fs, io::Read, path::PathBuf};

pub const MAX_FILE_BYTES: u64 = 256 * 1024;

#[derive(Serialize)]
pub struct Match {
    pub path: PathBuf,
    pub line: usize,
    pub text: String,
}

pub fn search(project: &Project, query: &str, budget: usize) -> Result<Vec<Match>> {
    ensure!(!query.trim().is_empty(), "search query is empty");
    ensure!(
        (2..=20_000).contains(&budget),
        "byte budget must be between 2 and 20000"
    );
    let query = query.to_lowercase();
    let mut matches = Vec::new();
    let mut seen = HashSet::new();
    let mut remaining = budget - 2;
    for path in files(project)? {
        let Some(content) = source(project, &path)? else {
            continue;
        };
        for (index, text) in content.lines().enumerate() {
            if !text.to_lowercase().contains(&query) {
                continue;
            }
            let excerpt = text.chars().take(300).collect::<String>();
            if seen.contains(&excerpt) {
                continue;
            }
            let item = Match {
                path: path.clone(),
                line: index + 1,
                text: excerpt,
            };
            let size = serde_json::to_vec(&item)?.len() + usize::from(!matches.is_empty());
            if size > remaining {
                continue;
            }
            remaining -= size;
            seen.insert(item.text.clone());
            matches.push(item);
        }
    }
    Ok(matches)
}

pub fn files(project: &Project) -> Result<Vec<PathBuf>> {
    let excluded = if project.state.join("config.toml").exists() {
        project.config()?.0.context_exclude
    } else {
        Vec::new()
    };
    Ok(project
        .files()?
        .into_iter()
        .filter(|path| !sensitive(path) && !excluded.iter().any(|prefix| path.starts_with(prefix)))
        .collect())
}

pub fn source(project: &Project, path: &std::path::Path) -> Result<Option<String>> {
    ensure!(
        path.is_relative()
            && path
                .components()
                .all(|component| { matches!(component, std::path::Component::Normal(_)) }),
        "source path must resolve inside the repository"
    );
    if sensitive(path) {
        return Ok(None);
    }
    let absolute = project.root.join(path);
    if ensure_real_path(&absolute).is_err() || !absolute.is_file() {
        return Ok(None);
    }
    let file = fs::File::open(absolute)?;
    if file.metadata()?.len() > MAX_FILE_BYTES {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES || bytes.contains(&0) {
        return Ok(None);
    }
    Ok(String::from_utf8(bytes).ok())
}

fn sensitive(path: &std::path::Path) -> bool {
    path.components().any(|part| {
        let part = part.as_os_str().to_string_lossy().to_lowercase();
        part == ".env"
            || part.starts_with(".env.")
            || matches!(
                part.as_str(),
                ".aws" | ".ssh" | ".git" | ".npmrc" | "credentials"
            )
            || [".pem", ".key", ".p12", ".pfx"]
                .iter()
                .any(|suffix| part.ends_with(suffix))
    })
}
