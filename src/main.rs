mod commands;
mod config;
mod gitconfig;
mod shell;

use anyhow::Result;

fn main() -> Result<()> {
    commands::run()
}
