use crate::{
    context,
    project::{digest, ensure_real_path, Project},
    syntax,
};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

const SCHEMA: &str = include_str!("../assets/sql/index.sql");

#[derive(Default, Serialize)]
pub struct IndexStats {
    pub indexed: usize,
    pub unchanged: usize,
    pub removed: usize,
}

#[derive(Serialize)]
pub struct Symbol {
    pub path: PathBuf,
    pub name: String,
    pub kind: String,
    pub first_line: usize,
    pub last_line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excerpt: Option<String>,
}

#[derive(Serialize)]
pub struct CallSite {
    pub path: PathBuf,
    pub line: usize,
}

pub struct Index(Connection);

impl Index {
    pub fn open(project: &Project) -> Result<Self> {
        let directory = project.state.join("index");
        ensure_real_path(&directory)?;
        fs::create_dir_all(&directory)?;
        let path = directory.join("context-v2.sqlite");
        for entry in [&path, &directory.join("context-v2.sqlite-journal")] {
            ensure_real_path(entry)?;
        }
        let connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(3))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.execute_batch(SCHEMA)?;
        Ok(Self(connection))
    }

    pub fn refresh(&mut self, project: &Project) -> Result<IndexStats> {
        let transaction = self.0.transaction()?;
        let mut stats = IndexStats::default();
        let mut seen = HashSet::new();
        for path in context::files(project)? {
            let Some(source) = context::source(project, &path)? else {
                continue;
            };
            let key = path.to_str().context("source path is not UTF-8")?;
            let hash = digest(source.as_bytes());
            seen.insert(key.to_owned());
            let previous: Option<String> = transaction
                .query_row(
                    "SELECT content_sha FROM source WHERE path = ?1",
                    [key],
                    |row| row.get(0),
                )
                .optional()?;
            if previous.as_ref() == Some(&hash) {
                stats.unchanged += 1;
                continue;
            }
            transaction.execute("DELETE FROM source WHERE path = ?1", [key])?;
            transaction.execute("DELETE FROM source_fts WHERE path = ?1", [key])?;
            transaction.execute(
                "INSERT INTO source (path, content_sha) VALUES (?1, ?2)",
                params![key, hash],
            )?;
            transaction.execute(
                "INSERT INTO source_fts (path, body) VALUES (?1, ?2)",
                params![key, source],
            )?;
            if let Some(language) = syntax::language(&path) {
                let mut statement = transaction.prepare(
                    "INSERT INTO symbol (path, name, kind, first_line, last_line) VALUES (?1, ?2, ?3, ?4, ?5)",
                )?;
                let syntax = syntax::parse(language, &source)?;
                for definition in syntax.definitions {
                    statement.execute(params![
                        key,
                        definition.name,
                        definition.kind,
                        i64::try_from(definition.first_line)?,
                        i64::try_from(definition.last_line)?
                    ])?;
                }
                let mut insert_call = transaction.prepare(
                    "INSERT INTO call_site (path, name, source_line) VALUES (?1, ?2, ?3)",
                )?;
                for call in syntax.calls {
                    insert_call.execute(params![key, call.name, i64::try_from(call.line)?])?;
                }
            }
            stats.indexed += 1;
        }

        let existing = {
            let mut query = transaction.prepare("SELECT path FROM source")?;
            let rows = query.query_map([], |row| row.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for path in existing {
            if !seen.contains(&path) {
                transaction.execute("DELETE FROM source WHERE path = ?1", [&path])?;
                transaction.execute("DELETE FROM source_fts WHERE path = ?1", [&path])?;
                stats.removed += 1;
            }
        }
        transaction.commit()?;
        Ok(stats)
    }

    pub fn symbols(&self, name: &str) -> Result<Vec<Symbol>> {
        let mut query = self.0.prepare(
            "SELECT path, name, kind, first_line, last_line FROM symbol WHERE name = ?1
             ORDER BY path COLLATE BINARY, first_line LIMIT 40",
        )?;
        let results = query.query_map([name], |row| {
            Ok(Symbol {
                path: PathBuf::from(row.get::<_, String>(0)?),
                name: row.get(1)?,
                kind: row.get(2)?,
                first_line: read_line(row, 3)?,
                last_line: read_line(row, 4)?,
                excerpt: None,
            })
        })?;
        Ok(results.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn packet(&self, project: &Project, name: &str, budget: usize) -> Result<Vec<Symbol>> {
        ensure!(
            (2..=20_000).contains(&budget),
            "symbol byte budget must be between 2 and 20000"
        );
        let mut remaining = budget - 2;
        let mut result = Vec::new();
        for mut symbol in self.symbols(name)? {
            let Some(content) = context::source(project, &symbol.path)? else {
                continue;
            };
            let hash: String = self.0.query_row(
                "SELECT content_sha FROM source WHERE path = ?1",
                [symbol.path.to_string_lossy().as_ref()],
                |row| row.get(0),
            )?;
            if digest(content.as_bytes()) != hash {
                continue;
            }
            let text = content
                .lines()
                .skip(symbol.first_line.saturating_sub(1))
                .take(
                    symbol
                        .last_line
                        .saturating_sub(symbol.first_line)
                        .saturating_add(1)
                        .min(60),
                )
                .flat_map(|line| line.chars().take(240).chain(std::iter::once('\n')))
                .take(2500)
                .collect();
            symbol.excerpt = Some(text);
            let separator = usize::from(!result.is_empty());
            let mut size = serde_json::to_vec(&symbol)?.len() + separator;
            if size > remaining {
                symbol.excerpt = None;
                size = serde_json::to_vec(&symbol)?.len() + separator;
            }
            if size <= remaining {
                result.push(symbol);
                remaining -= size;
            }
        }
        Ok(result)
    }

    pub fn calls(&self, name: &str) -> Result<Vec<CallSite>> {
        let mut query = self.0.prepare(
            "SELECT DISTINCT path, source_line FROM call_site WHERE name = ?1
             ORDER BY path COLLATE BINARY, source_line LIMIT 40",
        )?;
        let results = query.query_map([name], |row| {
            Ok(CallSite {
                path: PathBuf::from(row.get::<_, String>(0)?),
                line: read_line(row, 1)?,
            })
        })?;
        Ok(results.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn search(&self, text: &str) -> Result<Vec<PathBuf>> {
        ensure!(!text.trim().is_empty(), "index query is empty");
        let phrase = format!("\"{}\"", text.replace('"', "\"\""));
        let mut query = self.0.prepare(
            "SELECT path FROM source_fts WHERE source_fts MATCH ?1 ORDER BY rank, path LIMIT 40",
        )?;
        let results = query.query_map([phrase], |row| {
            Ok(Path::new(&row.get::<_, String>(0)?).to_path_buf())
        })?;
        Ok(results.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

fn read_line(row: &rusqlite::Row<'_>, column: usize) -> rusqlite::Result<usize> {
    let line: i64 = row.get(column)?;
    usize::try_from(line).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(column, line))
}
