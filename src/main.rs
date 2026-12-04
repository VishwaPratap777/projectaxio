use anyhow::Result;

mod approval;
mod cli;
mod context;
mod index;
mod integrations;
mod policy;
mod project;
mod syntax;
mod task;
mod verify;

fn main() -> Result<std::process::ExitCode> {
    cli::run()
}
