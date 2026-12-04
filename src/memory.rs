use crate::{
    context,
    project::{digest, ensure_real_path, write_new, Project},
};
use anyhow::{ensure, Result};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Architecture,
    Api,
    Database,
    Module,
    Convention,
    Decision,
    KnownBug,
}

#[derive(Deserialize, Serialize)]
pub struct Note {
    pub schema_version: u32,
    pub topic: Topic,
    pub body: String,
    pub source: PathBuf,
    pub revision: String,
    pub source_digest: String,
}

pub fn remember(project: &Project, topic: Topic, body: String, source: PathBuf) -> Result<Note> {
    ensure!(
        !body.trim().is_empty() && body.len() <= 4096,
        "note must contain 1 to 4096 bytes"
    );
    ensure!(
        context::files(project)?.contains(&source),
        "source is excluded or outside the repository"
    );
    let content = context::source(project, &source)?
        .ok_or_else(|| anyhow::anyhow!("source is unavailable or unreadable"))?;
    let revision = project.head()?;
    let object = format!("{revision}:{}", source.display());
    let original = project.git(&["cat-file", "blob", &object])?;
    ensure!(
        original.stdout == content.as_bytes(),
        "source differs from the committed revision"
    );
    let note = Note {
        schema_version: 1,
        topic,
        body,
        source,
        revision,
        source_digest: digest(content.as_bytes()),
    };
    let record = serde_json::to_vec_pretty(&note)?;
    let path = note_dir(project).join(format!("{}.json", digest(&record)));
    write_new(&path, &record)?;
    Ok(note)
}

fn note_dir(project: &Project) -> PathBuf {
    project.state.join("memory").join("records")
}

#[derive(Serialize)]
pub struct FoundNote {
    pub note: Note,
    pub stale: bool,
}

pub fn find(project: &Project, query: &str, limit: usize) -> Result<Vec<FoundNote>> {
    ensure!(!query.trim().is_empty(), "memory query is empty");
    ensure!(
        (1..=30).contains(&limit),
        "memory limit must be between 1 and 30"
    );
    let directory = note_dir(project);
    ensure_real_path(&directory)?;
    if !directory.is_dir() {
        return Ok(Vec::new());
    }

    let query = query.to_lowercase();
    let paths = context::files(project)?;
    let mut records = fs::read_dir(directory)?
        .map(|item| item.map(|item| item.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    records.sort();
    let mut results = Vec::new();
    for path in records {
        if path.extension() != Some(Path::new("json").as_os_str())
            || ensure_real_path(&path).is_err()
        {
            continue;
        }
        if path.metadata()?.len() > 64 * 1024 {
            continue;
        }
        let note: Note = serde_json::from_slice(&fs::read(path)?)?;
        if note.schema_version != 1 || !note.body.to_lowercase().contains(&query) {
            continue;
        }
        let current = if paths.contains(&note.source) {
            context::source(project, &note.source)?.map(|content| digest(content.as_bytes()))
        } else {
            None
        };
        let stale = current.as_ref() != Some(&note.source_digest);
        results.push(FoundNote { note, stale });
        if results.len() == limit {
            break;
        }
    }
    Ok(results)
}
