use crate::{
    approval, checkpoint, context, delivery,
    guides::Guide,
    index::Index,
    integrations::{self, Host},
    memory::{self, Topic},
    policy::{self, Kind, Mode},
    project::Project,
    quality::{self, Anchor},
    spec,
    task::Task,
    usage::{self, Tokens},
    verify,
};
use anyhow::{ensure, Result};
use clap::{Args, Parser, Subcommand};
use serde_json::{json, Value};
use std::{
    path::{Component, Path},
    process::ExitCode,
};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Initialize Axiom in the current Git project.
    Init,
    /// Install the project skill for Codex, Claude Code, or both.
    Install {
        #[arg(value_enum, default_value = "both")]
        host: Host,
    },
    /// Retrieve exactly one workflow guide on demand.
    Guide {
        #[arg(value_enum)]
        stage: Guide,
    },
    /// Open a feature task.
    Build(OpenTask),
    /// Open a bug task.
    Fix(OpenTask),
    /// Open a planning-only task.
    Plan(OpenTask),
    /// Record acceptance criteria, scope, and investigation.
    Specify {
        id: String,
        #[arg(long)]
        path: Vec<String>,
        #[arg(long)]
        criterion: Vec<String>,
        #[arg(long)]
        plan: Option<String>,
        #[arg(long)]
        root_cause: Option<String>,
        /// Inspected source or test supporting the diagnosis, as path:line.
        #[arg(long)]
        root_cause_source: Option<String>,
        /// Map a one-based acceptance criterion to a configured check with N=check-name.
        #[arg(long = "criterion-check")]
        criterion_checks: Vec<String>,
    },
    /// Export a Markdown specification from the current task.
    Spec { id: String },
    /// Record the task digest explicitly approved by the human reviewer.
    ApproveRisk { id: String, reviewed_digest: String },
    /// Record a task checkpoint without changing repository files.
    Checkpoint { id: String, label: String },
    /// Recover task state or inspect a saved checkpoint.
    Resume {
        id: String,
        #[arg(long)]
        checkpoint: Option<String>,
    },
    /// Search repository text within a JSON byte budget.
    Context {
        query: String,
        #[arg(long)]
        budget: Option<usize>,
        #[arg(long)]
        task: Option<String>,
    },
    /// Refresh the local source index and optionally query full-text search.
    Index {
        #[arg(long)]
        search: Option<String>,
    },
    /// Find definitions for a Rust or TypeScript symbol.
    Symbol {
        name: String,
        #[arg(long, default_value_t = 6000)]
        budget: usize,
    },
    /// Save a project note with a committed source reference.
    Remember {
        topic: Topic,
        note: String,
        source: std::path::PathBuf,
    },
    /// Find saved project notes and see whether their sources changed.
    Memory {
        query: String,
        #[arg(long, default_value_t = 5)]
        limit: usize,
    },
    /// List configured commands for human review or read/run checks for a task.
    Verify {
        id: String,
        #[arg(long)]
        approve_config: Option<String>,
    },
    /// Record delivery when all criteria have current passing evidence.
    Complete { id: String },
    /// Review the current diff scope and classify affected paths.
    Review {
        id: String,
        #[arg(long, requires = "snapshot")]
        record: Option<std::path::PathBuf>,
        #[arg(long, requires = "record")]
        snapshot: Option<String>,
    },
    /// Summarize observed verification time for a task.
    Stats { id: String },
    /// Record cumulative tokens reported for this task by the agent host.
    RecordUsage {
        id: String,
        #[arg(long)]
        provider: String,
        #[arg(long)]
        input: u64,
        #[arg(long)]
        output: u64,
        #[arg(long)]
        cached_input: u64,
    },
    /// Inspect the repository and its Axiom configuration.
    Doctor,
}

#[derive(Args)]
struct OpenTask {
    summary: String,
    #[arg(long)]
    path: Vec<String>,
    #[arg(long)]
    criterion: Vec<String>,
    #[arg(long)]
    plan: Option<String>,
    #[arg(long, value_enum)]
    mode: Option<Mode>,
}

fn described_task(project: &Project, task: Task) -> Result<Value> {
    let approved = task.route.mode == Mode::Deep && approval::matches(project, &task)?;
    let stage = if delivery::current(project, &task)? {
        "complete"
    } else {
        task.stage_with_approval(approved)
    };
    Ok(json!({ "stage": stage, "task": task,
        "task_digest": task.digest()?, "risk_approved": approved }))
}

fn normalize_paths(paths: Vec<String>) -> Result<Vec<String>> {
    let mut normalized = Vec::new();
    for path in paths {
        ensure!(
            !path.is_empty()
                && Path::new(&path).components().all(|component| {
                    matches!(component, Component::Normal(_) | Component::CurDir)
                }),
            "scope path must be relative to the project: {path}"
        );
        let parts = Path::new(&path)
            .components()
            .filter_map(|component| match component {
                Component::Normal(part) => part.to_str(),
                _ => None,
            })
            .collect::<Vec<_>>();
        normalized.push(if parts.is_empty() {
            ".".into()
        } else {
            parts.join("/")
        });
    }
    normalized.sort();
    normalized.dedup();
    Ok(normalized)
}

fn validate_text(values: &[String]) -> Result<()> {
    ensure!(
        values.iter().all(|value| !value.trim().is_empty()),
        "entries must contain text"
    );
    Ok(())
}

fn open(project: &Project, kind: Kind, args: OpenTask) -> Result<Value> {
    let scope = normalize_paths(args.path)?;
    validate_text(&args.criterion)?;
    project.config()?;
    described_task(
        project,
        Task::create(
            project,
            kind,
            args.summary,
            scope,
            args.criterion,
            args.plan,
            args.mode,
        )?,
    )
}

pub fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    if let Action::Guide { stage } = cli.command {
        print!("{}", stage.content());
        return Ok(ExitCode::SUCCESS);
    }
    let project = Project::discover()?;
    let mut success = true;
    let payload = match cli.command {
        Action::Guide { .. } => unreachable!("guide is handled before project discovery"),
        Action::Init => {
            project.init()?;
            json!({ "configuration": project.state.join("config.toml") })
        }
        Action::Install { host } => json!({ "skills": integrations::install(&project, host)? }),
        Action::Build(args) => open(&project, Kind::Feature, args)?,
        Action::Fix(args) => open(&project, Kind::Bug, args)?,
        Action::Plan(args) => open(&project, Kind::Plan, args)?,
        Action::Specify {
            id,
            path,
            criterion,
            plan,
            root_cause,
            root_cause_source,
            criterion_checks,
        } => {
            let path = normalize_paths(path)?;
            validate_text(&criterion)?;
            if let Some(cause) = &root_cause {
                ensure!(!cause.trim().is_empty(), "root cause must contain text");
            }
            let _lock = Task::lock(&project, &id)?;
            let mut task = Task::load(&project, &id)?;
            if !path.is_empty() {
                task.scope = path;
                task.route =
                    policy::route(task.kind, &task.summary, &task.scope, Some(task.route.mode));
            }
            if !criterion.is_empty() {
                task.criteria = criterion;
                task.criterion_checks.clear();
            }
            if plan.is_some() {
                task.plan = plan;
            }
            if root_cause.is_some() || root_cause_source.is_some() {
                ensure!(
                    task.kind == Kind::Bug,
                    "root-cause evidence applies to bug tasks"
                );
                let source = root_cause_source.as_deref().ok_or_else(|| {
                    anyhow::anyhow!("record an inspected source with --root-cause-source path:line")
                })?;
                ensure!(
                    root_cause.is_some() || task.root_cause.is_some(),
                    "record a root cause with its evidence"
                );
                task.root_cause = root_cause.or(task.root_cause);
                task.root_cause_evidence = Some(Anchor::inspect(&project, source)?);
            }
            if !criterion_checks.is_empty() {
                let (config, _) = project.config()?;
                for mapping in criterion_checks {
                    let (number, check) = mapping.split_once('=').ok_or_else(|| {
                        anyhow::anyhow!("criterion check must have format N=check-name")
                    })?;
                    let index: usize = number.parse()?;
                    ensure!(
                        (1..=task.criteria.len()).contains(&index),
                        "criterion does not exist: {index}"
                    );
                    ensure!(
                        config.checks.iter().any(|entry| entry.name == check),
                        "unknown check: {check}"
                    );
                    task.criterion_checks.insert(index, check.into());
                }
            }
            task.save(&project)?;
            described_task(&project, task)?
        }
        Action::Spec { id } => {
            let _lock = Task::lock(&project, &id)?;
            let task = Task::load(&project, &id)?;
            json!({ "spec": spec::export(&project, &task)? })
        }
        Action::ApproveRisk {
            id,
            reviewed_digest,
        } => {
            let _lock = Task::lock(&project, &id)?;
            let task = Task::load(&project, &id)?;
            approval::record(&project, &task, reviewed_digest)?;
            described_task(&project, task)?
        }
        Action::Checkpoint { id, label } => {
            let _lock = Task::lock(&project, &id)?;
            let task = Task::load(&project, &id)?;
            json!({ "checkpoint": checkpoint::save(&project, task, &label)? })
        }
        Action::Resume { id, checkpoint } => {
            let task = Task::load(&project, &id)?;
            if let Some(label) = checkpoint {
                let saved = checkpoint::load(&project, &task, &label)?;
                let revision_changed = saved.revision != project.head()?;
                let task_changed = saved.task.digest()? != task.digest()?;
                json!({ "checkpoint": saved, "current": described_task(&project, task)?,
                    "revision_changed": revision_changed, "task_changed": task_changed })
            } else {
                described_task(&project, task)?
            }
        }
        Action::Context {
            query,
            budget,
            task,
        } => {
            let task = task.map(|id| Task::load(&project, &id)).transpose()?;
            let default = task
                .as_ref()
                .map_or(Mode::Standard, |task| task.route.mode)
                .context_budget();
            let budget = budget.unwrap_or(default);
            let matches = context::search(&project, &query, budget)?;
            let bytes = serde_json::to_vec(&matches)?.len();
            if let Some(task) = &task {
                let _lock = Task::lock(&project, &task.id)?;
                usage::record_context(&project, task, bytes)?;
            }
            json!({ "matches": matches, "payload_bytes": bytes, "budget_bytes": budget,
                "estimated_context_tokens": bytes.div_ceil(4) })
        }
        Action::Index { search } => {
            let mut index = Index::open(&project)?;
            let refresh = index.refresh(&project)?;
            let matches = search
                .as_deref()
                .map(|phrase| index.search(phrase))
                .transpose()?;
            json!({ "refresh": refresh, "matches": matches })
        }
        Action::Symbol { name, budget } => {
            let mut index = Index::open(&project)?;
            index.refresh(&project)?;
            json!({ "definitions": index.packet(&project, &name, budget)?, "syntactic_calls": index.calls(&name)? })
        }
        Action::Remember {
            topic,
            note,
            source,
        } => json!({ "note": memory::remember(&project, topic, note, source)? }),
        Action::Memory { query, limit } => {
            json!({ "notes": memory::find(&project, &query, limit)? })
        }
        Action::Verify { id, approve_config } => {
            let _lock = Task::lock(&project, &id)?;
            let task = Task::load(&project, &id)?;
            if let Some(approved) = approve_config {
                let evidence = verify::run(&project, &task, &approved)?;
                success = evidence.passed();
                json!({ "checks_passed": success, "acceptance_verified": evidence.acceptance_verified(&task), "delivery_ready": delivery::ready(&project, &task, &evidence)?, "evidence": evidence })
            } else {
                match verify::inspect(&project, &task) {
                    Ok(Some(evidence)) => {
                        success = evidence.passed();
                        json!({ "checks_passed": success, "acceptance_verified": evidence.acceptance_verified(&task), "delivery_ready": delivery::ready(&project, &task, &evidence)?, "evidence": evidence })
                    }
                    result => {
                        let status = match result {
                            Ok(None) => "pending",
                            Err(error) if error.is::<verify::StaleEvidence>() => "stale",
                            Err(error) => return Err(error),
                            Ok(Some(_)) => unreachable!("current evidence handled above"),
                        };
                        let (_, config_digest) = project.config()?;
                        success = false;
                        json!({ "status": status, "config_digest": config_digest,
                            "configuration": project.state.join("config.toml") })
                    }
                }
            }
        }
        Action::Complete { id } => {
            let _lock = Task::lock(&project, &id)?;
            let task = Task::load(&project, &id)?;
            json!({ "delivery": delivery::record(&project, &task)?, "stage": "complete" })
        }
        Action::Review {
            id,
            record,
            snapshot,
        } => {
            let _lock = Task::lock(&project, &id)?;
            let task = Task::load(&project, &id)?;
            let changed = verify::changed_files(&project, &task.base_revision)?;
            let paths = changed
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            let route = policy::route(task.kind, &task.summary, &paths, Some(task.route.mode));
            if let (Some(path), Some(snapshot)) = (record, snapshot) {
                quality::record(&project, &task, &path, &snapshot)?;
            }
            let mut categories = task.route.required_checks.clone();
            for category in &route.required_checks {
                if !categories.contains(category) {
                    categories.push(*category);
                }
            }
            let coverage = quality::coverage(&project, &task, None, &categories)?;
            json!({ "task_id": id, "changed_paths": changed, "route": route,
                "required_review_aspects": quality::ASPECTS, "quality": coverage })
        }
        Action::Stats { id } => {
            let task = Task::load(&project, &id)?;
            json!({ "task_id": id, "verification": verify::stats(&project, &task)?,
                "usage": usage::read(&project, &task)? })
        }
        Action::RecordUsage {
            id,
            provider,
            input,
            output,
            cached_input,
        } => {
            let _lock = Task::lock(&project, &id)?;
            let task = Task::load(&project, &id)?;
            usage::set_provider_totals(
                &project,
                &task,
                Tokens {
                    provider,
                    input,
                    output,
                    cached_input,
                },
            )?;
            json!({ "usage": usage::read(&project, &task)? })
        }
        Action::Doctor => {
            let config = project.config();
            success = config.is_ok();
            json!({
                "root": project.root,
                "configuration_ok": success,
                "configuration_error": config.err().map(|error| error.to_string()),
            })
        }
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({ "version": 1, "result": payload }))?
    );
    Ok(if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
