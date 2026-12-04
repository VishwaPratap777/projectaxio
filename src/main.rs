use anyhow::Result;

mod cli;
mod context;
mod integrations;
mod policy;
mod project;
mod task;
mod verify;

fn main() -> Result<std::process::ExitCode> {
    cli::run()
}
