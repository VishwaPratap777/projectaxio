use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Fast,
    Standard,
    Deep,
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
}

pub fn route(kind: Kind, summary: &str, paths: &[String], requested: Option<Mode>) -> Route {
    let mut mode = match kind {
        Kind::Bug => Mode::Fast,
        Kind::Feature | Kind::Plan => Mode::Standard,
    };
    let mut reasons = vec![format!("Default for {kind:?}")];
    let summary = summary.to_ascii_lowercase();
    for (label, signals) in [
        ("database", &["migration", "schema change", "drop table"][..]),
        ("security", &["authorization", "authentication", "access control", "credentials"][..]),
        ("architecture", &["breaking change", "architecture", "irreversible"][..]),
    ] {
        if signals.iter().any(|signal| summary.contains(signal)) {
            mode = Mode::Deep;
            reasons.push(format!("Request indicates {label} risk"));
        }
    }
    for path in paths {
        let path = path.to_ascii_lowercase();
        if path.split('/').any(|part| {
            matches!(part, "migrations" | "auth" | "permissions" | "security")
        }) || path.ends_with("/schema.sql") || path == "schema.sql"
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
    Route { mode, reasons }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_overrides_fast_mode() {
        let result = route(Kind::Bug, "Rename a column", &["db/migrations/01.sql".into()], Some(Mode::Fast));
        assert_eq!(result.mode, Mode::Deep);
        assert!(result.reasons.iter().any(|reason| reason.contains("Sensitive path")));
    }

    #[test]
    fn ordinary_bug_uses_fast_mode() {
        assert_eq!(route(Kind::Bug, "Fix a typo", &[], None).mode, Mode::Fast);
    }
}
