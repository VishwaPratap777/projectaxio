use crate::project::CheckCategory;
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Fast,
    Standard,
    Deep,
}

impl Mode {
    pub fn context_budget(self) -> usize {
        match self {
            Self::Fast => 2500,
            Self::Standard => 6000,
            Self::Deep => 12_000,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Feature,
    Bug,
    Plan,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Route {
    pub mode: Mode,
    pub reasons: Vec<String>,
    #[serde(default)]
    pub required_checks: Vec<CheckCategory>,
}

pub fn route(kind: Kind, summary: &str, paths: &[String], requested: Option<Mode>) -> Route {
    let mut mode = match kind {
        Kind::Bug => Mode::Fast,
        Kind::Feature | Kind::Plan => Mode::Standard,
    };
    let mut required_checks = Vec::new();
    let mut reasons = vec![format!("Default for {kind:?}")];
    let summary = summary.to_ascii_lowercase();
    for (label, signals) in [
        (
            "database",
            &["migration", "schema change", "drop table"][..],
        ),
        (
            "security",
            &[
                "authorization",
                "authentication",
                "access control",
                "credentials",
            ][..],
        ),
        (
            "architecture",
            &["breaking change", "architecture", "irreversible"][..],
        ),
    ] {
        if signals.iter().any(|signal| summary.contains(signal)) {
            mode = Mode::Deep;
            reasons.push(format!("Request indicates {label} risk"));
        }
    }
    for path in paths {
        let path = path.to_ascii_lowercase();
        if path
            .split('/')
            .any(|part| matches!(part, "migrations" | "auth" | "permissions" | "security"))
            || path.ends_with("/schema.sql")
            || path == "schema.sql"
        {
            mode = Mode::Deep;
            reasons.push(format!("Sensitive path: {path}"));
        }
    }
    if let Some(requested) = requested {
        if mode == Mode::Deep && requested < mode {
            reasons.push("Override cannot lower high-risk workflow".into());
        } else {
            mode = requested;
            reasons.push(format!("Requested {requested:?} workflow"));
        }
    }
    let database_path = paths.iter().any(|path| {
        path.to_ascii_lowercase()
            .split('/')
            .any(|part| matches!(part, "migrations" | "schema.sql"))
    });
    let security_path = paths.iter().any(|path| {
        path.to_ascii_lowercase()
            .split('/')
            .any(|part| matches!(part, "auth" | "permissions" | "security"))
    });
    if database_path
        || reasons
            .iter()
            .any(|reason| reason == "Request indicates database risk")
    {
        required_checks.extend([CheckCategory::Migration, CheckCategory::Rollback]);
    }
    if security_path
        || reasons
            .iter()
            .any(|reason| reason == "Request indicates security risk")
    {
        required_checks.push(CheckCategory::Security);
    }
    if ["api change", "api contract", "breaking change"]
        .iter()
        .any(|signal| summary.contains(signal))
        || paths
            .iter()
            .any(|path| path.ends_with("openapi.yaml") || path.ends_with("openapi.json"))
    {
        mode = mode.max(Mode::Standard);
        required_checks.push(CheckCategory::ApiCompatibility);
        reasons.push("API contract requires compatibility checks".into());
    }
    Route {
        mode,
        reasons,
        required_checks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_overrides_fast_mode() {
        let result = route(
            Kind::Bug,
            "Rename a column",
            &["db/migrations/01.sql".into()],
            Some(Mode::Fast),
        );
        assert_eq!(result.mode, Mode::Deep);
        assert!(result
            .reasons
            .iter()
            .any(|reason| reason.contains("Sensitive path")));
    }

    #[test]
    fn ordinary_bug_uses_fast_mode() {
        assert_eq!(route(Kind::Bug, "Fix a typo", &[], None).mode, Mode::Fast);
    }
}
