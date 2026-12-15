//! Command line for the benchmark harness. See docs/reference/benchmarks.md.

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(about = "Measures editor startup, idle memory and idle CPU")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the processes whose command line contains MATCHES, and their descendants, as JSON.
    Sample {
        #[arg(long)]
        matches: String,
        /// Print a table for reading instead of JSON.
        #[arg(long)]
        table: bool,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Sample { matches, table } => {
            let procs =
                bench::procs::sample(&bench::procs::snapshot()?, &matches, std::process::id());
            if table {
                print!("{}", bench::procs::table(&procs));
            } else {
                println!("{}", serde_json::to_string(&procs)?);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    #[test]
    fn cli_is_valid() {
        super::Cli::command().debug_assert();
    }
}
