use crate::{
    context,
    project::{atomic_write, digest, ensure_real_path, CheckCategory, Config, Project},
    task::Task,
    verify::{self, Evidence},
};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

pub const ASPECTS: [&str; 13] = [
    "functionality",
    "security",
    "performance",
    "reliability",
    "architecture",
    "compatibility",
    "concurrency",
    "edge_cases",
    "error_handling",
    "dependencies",
    "data_integrity",
    "maintainability",
    "test_integrity",
];

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub location: String,
    revision: String,
    content_digest: String,
}

impl Anchor {
    pub fn inspect(project: &Project, location: &str) -> Result<Self> {
        Self::from_inventory(project, location, &context::files(project)?)
    }

    fn from_inventory(project: &Project, location: &str, inventory: &[PathBuf]) -> Result<Self> {
        let (path, line) = location
            .rsplit_once(':')
            .context("expected a repository path and line, such as src/lib.rs:12")?;
        let line: usize = line
            .parse()
            .context("source line must be a positive integer")?;
        ensure!(
            inventory
                .binary_search_by(|file| file.as_path().cmp(Path::new(path)))
                .is_ok(),
            "evidence must reference an eligible repository file: {path}"
        );
        let source = context::source(project, Path::new(path))?
            .with_context(|| format!("cannot inspect source at {location}"))?;
        ensure!(
            line > 0 && source.lines().nth(line - 1).is_some(),
            "source line does not exist: {location}"
        );
        Ok(Self {
            location: location.into(),
            revision: project.head()?,
            content_digest: digest(source.as_bytes()),
        })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
enum Reference {
    Source { location: String },
    Documentation { location: String },
    Check { name: String },
}

impl Reference {
    fn validate(&self, project: &Project, config: &Config, inventory: &[PathBuf]) -> Result<()> {
        match self {
            Self::Source { location } | Self::Documentation { location } => {
                Anchor::from_inventory(project, location, inventory)?;
            }
            Self::Check { name } => {
                ensure!(
                    config.checks.iter().any(|check| &check.name == name),
                    "unknown evidence check: {name}"
                );
            }
        }
        Ok(())
    }

    fn current(&self, evidence: &Evidence) -> bool {
        match self {
            Self::Check { name } => evidence.check_passed(name),
            Self::Source { .. } | Self::Documentation { .. } => true,
        }
    }
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Checked,
    NotApplicable,
    Blocked,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Assessment {
    outcome: Outcome,
    note: String,
    #[serde(default)]
    evidence: Vec<Reference>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Finding {
    summary: String,
    evidence: Vec<Reference>,
    resolution: Option<Resolution>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Resolution {
    note: String,
    evidence: Vec<Reference>,
    regression_check: Option<String>,
    no_regression_test_reason: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Report {
    #[serde(default)]
    aspects: BTreeMap<String, Assessment>,
    #[serde(default)]
    findings: BTreeMap<String, Finding>,
}

#[derive(Deserialize, Serialize)]
struct RecordedReview {
    snapshot: String,
    report: Report,
}

#[derive(Serialize)]
pub struct Coverage {
    pub snapshot: String,
    pub review_current: bool,
    pub blockers: Vec<String>,
}

fn record_path(project: &Project, task: &Task) -> PathBuf {
    project
        .state
        .join("tasks")
        .join(&task.id)
        .join("quality.json")
}

fn read(project: &Project, task: &Task) -> Result<Option<RecordedReview>> {
    let path = record_path(project, task);
    ensure_real_path(&path)?;
    match fs::read(path) {
        Ok(raw) => Ok(Some(serde_json::from_slice(&raw)?)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn snapshot(task: &Task, configuration: &str, worktree: &str) -> Result<String> {
    Ok(digest(&serde_json::to_vec(&(
        1,
        task.digest()?,
        configuration,
        worktree,
    ))?))
}

pub fn review_digest(project: &Project, task: &Task) -> Result<Option<String>> {
    read(project, task)?
        .map(|review| Ok(digest(&serde_json::to_vec(&review)?)))
        .transpose()
}

fn required_aspects(categories: &[CheckCategory]) -> Vec<&'static str> {
    let mut required = vec!["functionality"];
    for (category, aspect) in [
        (CheckCategory::Security, "security"),
        (CheckCategory::ApiCompatibility, "compatibility"),
        (CheckCategory::Migration, "data_integrity"),
        (CheckCategory::Rollback, "reliability"),
    ] {
        if categories.contains(&category) {
            required.push(aspect);
        }
    }
    required
}

pub fn record(
    project: &Project,
    task: &Task,
    report_path: &Path,
    expected_snapshot: &str,
) -> Result<()> {
    let (config, configuration) = project.config()?;
    let worktree = verify::fingerprint(project)?;
    let current = snapshot(task, &configuration, &worktree)?;
    ensure!(
        current == expected_snapshot,
        "review snapshot is stale; inspect the current changes before recording"
    );
    const MAX_REPORT_BYTES: u64 = 256 * 1024;
    ensure!(
        fs::metadata(report_path)?.is_file(),
        "review report must be a regular file"
    );
    let file = fs::File::open(report_path)?;
    let mut report = String::new();
    file.take(MAX_REPORT_BYTES + 1)
        .read_to_string(&mut report)?;
    ensure!(
        report.len() as u64 <= MAX_REPORT_BYTES,
        "review report exceeds 256 KiB"
    );
    let report: Report = toml::from_str(&report).map_err(|error: toml::de::Error| {
        anyhow::anyhow!(
            "invalid review report TOML at byte range {:?}",
            error.span()
        )
    })?;
    let inventory = context::files(project)?;
    let previous = read(project, task)?;
    for (aspect, assessment) in &report.aspects {
        ensure!(
            ASPECTS.contains(&aspect.as_str()),
            "unknown review aspect: {aspect}"
        );
        ensure!(
            !assessment.note.trim().is_empty(),
            "{aspect} needs an observed conclusion, reason, or limitation"
        );
        if assessment.outcome == Outcome::Checked {
            ensure!(
                !assessment.evidence.is_empty(),
                "{aspect} needs supporting evidence"
            );
            if aspect == "functionality" {
                ensure!(
                    assessment.evidence.iter().any(|reference| match reference {
                        Reference::Check { name } => config.checks.iter().any(|check| {
                            check.name == *name && check.category == CheckCategory::Functionality
                        }),
                        _ => false,
                    }),
                    "functionality must cite a configured functionality check"
                );
            }
        }
        for reference in &assessment.evidence {
            reference.validate(project, &config, &inventory)?;
        }
    }
    if let Some(previous) = &previous {
        for (id, finding) in &previous.report.findings {
            let updated = report
                .findings
                .get(id)
                .with_context(|| format!("finding {id} cannot be removed; record a resolution"))?;
            ensure!(
                updated.summary == finding.summary
                    && serde_json::to_vec(&updated.evidence)?
                        == serde_json::to_vec(&finding.evidence)?,
                "original finding {id} cannot be rewritten"
            );
        }
    }
    for (id, finding) in &report.findings {
        ensure!(
            !id.trim().is_empty() && !finding.summary.trim().is_empty(),
            "findings need an ID and summary"
        );
        ensure!(
            !finding.evidence.is_empty(),
            "finding {id} needs supporting evidence"
        );
        if previous
            .as_ref()
            .is_none_or(|review| !review.report.findings.contains_key(id))
        {
            for reference in &finding.evidence {
                reference.validate(project, &config, &inventory)?;
            }
        }
        if let Some(resolution) = &finding.resolution {
            ensure!(
                !resolution.note.trim().is_empty() && !resolution.evidence.is_empty(),
                "resolution for {id} needs a correction and evidence"
            );
            for reference in &resolution.evidence {
                reference.validate(project, &config, &inventory)?;
            }
            match (
                &resolution.regression_check,
                &resolution.no_regression_test_reason,
            ) {
                (Some(name), None) => Reference::Check { name: name.clone() }
                    .validate(project, &config, &inventory)?,
                (None, Some(reason)) if !reason.trim().is_empty() => {}
                _ => bail!(
                    "resolution for {id} needs a regression check or a reason one is inapplicable"
                ),
            }
        }
    }
    ensure!(
        verify::fingerprint(project)? == worktree && project.config()?.1 == configuration,
        "worktree or configuration changed while recording the review"
    );
    let review = RecordedReview {
        snapshot: current,
        report,
    };
    atomic_write(
        &record_path(project, task),
        &serde_json::to_vec_pretty(&review)?,
    )
}

pub fn coverage(
    project: &Project,
    task: &Task,
    evidence: Option<&Evidence>,
    categories: &[CheckCategory],
) -> Result<Coverage> {
    let configuration = project.config()?.1;
    let worktree = verify::fingerprint(project)?;
    let snapshot = snapshot(task, &configuration, &worktree)?;
    let review = read(project, task)?;
    let mut blockers = Vec::new();
    let Some(review) = review else {
        blockers.push("record an evidence-backed review covering all required aspects".into());
        return Ok(Coverage {
            snapshot,
            review_current: false,
            blockers,
        });
    };
    if review.snapshot != snapshot {
        blockers.push("review is stale; reassess the current worktree and configuration".into());
    }
    let mut required = required_aspects(categories);
    let changed = verify::changed_files(project, &task.base_revision)?;
    if changed.iter().any(|path| {
        let name = path
            .file_name()
            .and_then(|part| part.to_str())
            .unwrap_or("");
        path.starts_with(".github/workflows")
            || path.components().any(|part| {
                matches!(
                    part.as_os_str().to_str(),
                    Some("tests" | "test" | "__tests__")
                )
            })
            || name.contains(".test.")
            || name.contains(".spec.")
            || name.starts_with("test_")
    }) {
        required.push("test_integrity");
    }
    for aspect in ASPECTS {
        match review.report.aspects.get(aspect) {
            None => blockers.push(format!("missing review aspect: {aspect}")),
            Some(entry) => match entry.outcome {
                Outcome::Blocked => blockers.push(format!("{aspect}: {}", entry.note)),
                Outcome::NotApplicable if required.contains(&aspect) => {
                    blockers.push(format!("{aspect} is required for this task"));
                }
                Outcome::Checked
                    if evidence.is_some_and(|receipt| {
                        entry
                            .evidence
                            .iter()
                            .any(|reference| !reference.current(receipt))
                    }) =>
                {
                    blockers.push(format!(
                        "{aspect} lacks a current passing check cited in the review"
                    ));
                }
                _ => {}
            },
        }
    }
    for (id, finding) in &review.report.findings {
        match &finding.resolution {
            None => blockers.push(format!("unresolved finding {id}: {}", finding.summary)),
            Some(resolution)
                if evidence.is_some_and(|receipt| {
                    resolution
                        .evidence
                        .iter()
                        .any(|reference| !reference.current(receipt))
                        || resolution
                            .regression_check
                            .as_ref()
                            .is_some_and(|name| !receipt.check_passed(name))
                }) =>
            {
                blockers.push(format!(
                    "finding {id} needs passing correction and regression evidence"
                ))
            }
            Some(_) => {}
        }
    }
    if let Some(evidence) = evidence {
        if evidence.worktree_digest != worktree || evidence.config_digest != configuration {
            blockers.push("verification and review inputs differ".into());
        }
        let recorded = digest(&serde_json::to_vec(&review)?);
        if evidence.review_digest.as_deref() != Some(recorded.as_str()) {
            blockers.push(
                "rerun verification after recording the current review or corrections".into(),
            );
        }
    }
    Ok(Coverage {
        review_current: review.snapshot == snapshot,
        snapshot,
        blockers,
    })
}
