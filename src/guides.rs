use clap::ValueEnum;

#[derive(Clone, Copy, ValueEnum)]
pub enum Guide {
    Understand,
    Specify,
    Plan,
    Implement,
    Debug,
    Test,
    Review,
    Security,
    Refactor,
    Verify,
    Remember,
    Resume,
}

impl Guide {
    pub fn content(self) -> &'static str {
        macro_rules! guide {
            ($stage:literal) => {
                include_str!(concat!("../assets/guides/", $stage, "/SKILL.md"))
            };
        }
        match self {
            Self::Understand => guide!("understand"),
            Self::Specify => guide!("specify"),
            Self::Plan => guide!("plan"),
            Self::Implement => guide!("implement"),
            Self::Debug => guide!("debug"),
            Self::Test => guide!("test"),
            Self::Review => guide!("review"),
            Self::Security => guide!("security"),
            Self::Refactor => guide!("refactor"),
            Self::Verify => guide!("verify"),
            Self::Remember => guide!("remember"),
            Self::Resume => guide!("resume"),
        }
    }
}
