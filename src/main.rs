use anyhow::Result;
use clap::{Parser, Subcommand};
use dotenv::dotenv;
use std::env::var as env_var;
use std::io::Write;

mod bun;
mod git;
mod rust;

use bun::BunCommands;
use git::GitCommands;
use rust::RustCommands;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
  #[command(subcommand)]
  command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
  Git {
    #[command(subcommand)]
    git_command: GitCommands,
  },
  Bun {
    #[command(subcommand)]
    bun_command: BunCommands,
  },
  Rust {
    #[command(subcommand)]
    rust_command: RustCommands,
  },
}

#[tokio::main]
async fn main() -> Result<()> {
  env_logger::builder()
    .filter_level(log::LevelFilter::Info)
    .format(|buf, record| write!(buf, "{}\n", record.args()))
    .init();
  dotenv().ok();
  let args = Args::parse();
  let github_user = env_var("GITHUB_USER").unwrap_or("rmnrp".into());
  match args.command {
    Commands::Git { git_command } => {
      git::handle_git(git_command, &github_user)?;
    }
    Commands::Bun { bun_command } => {
      bun::handle_bun(bun_command, &github_user)?;
    }
    Commands::Rust { rust_command } => {
      rust::handle_rust_command(rust_command, &github_user)?;
    }
  }
  Ok(())
}
