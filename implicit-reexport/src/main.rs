mod check;
mod config;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check named imports from project Python modules.
    Check(CheckArgs),
}

#[derive(Args)]
struct CheckArgs {
    /// Project root for module resolution and path patterns.
    #[arg(long, default_value = ".")]
    project: PathBuf,

    /// Standalone TOML or a pyproject.toml with tool settings.
    #[arg(long)]
    config: Option<PathBuf>,

    #[arg(long, value_enum, default_value = "text")]
    format: Format,

    /// Files or directories relative to the project root.
    paths: Vec<PathBuf>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(has_findings) => ExitCode::from(u8::from(has_findings)),
        Err(error) => {
            eprintln!("implicit-reexport: {error:#}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<bool> {
    let Command::Check(args) = cli.command;
    let root = args
        .project
        .canonicalize()
        .with_context(|| format!("Opening project {}", args.project.display()))?;
    anyhow::ensure!(
        root.is_dir(),
        "Project is not a directory: {}",
        root.display()
    );
    let config = config::Config::load(&root, args.config.as_deref())?;
    let findings = check::check(&root, &args.paths, &config)?;

    match args.format {
        Format::Text => {
            for finding in &findings {
                println!(
                    "{}:{}:{}: error[implicit-reexport] Module `{}` does not explicitly re-export `{}`",
                    finding.path, finding.line, finding.column, finding.provider, finding.name,
                );
            }
        }
        Format::Json => println!("{}", serde_json::to_string(&findings)?),
    }
    Ok(!findings.is_empty())
}
