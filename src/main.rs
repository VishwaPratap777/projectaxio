use anyhow::Result;

mod approval;
mod checkpoint;
mod cli;
mod context;
mod delivery;
mod guides;
mod index;
mod integrations;
mod memory;
mod policy;
mod project;
mod quality;
mod spec;
mod syntax;
mod task;
mod usage;
mod verify;

fn main() -> Result<std::process::ExitCode> {
    cli::run()
}
