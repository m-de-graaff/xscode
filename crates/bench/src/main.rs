//! Command line for the benchmark harness. See docs/reference/benchmarks.md.

use std::path::PathBuf;
#[cfg(windows)]
use std::time::Duration;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(about = "Measures editor startup, idle memory and idle CPU")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

// The Windows-only commands parse on every platform, so `--help` is the same everywhere, but
// their fields are read only on Windows.
#[cfg_attr(not(windows), allow(dead_code))]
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
    /// List visible top-level windows and the process that owns each (Windows only).
    Windows {
        /// Only windows whose title contains this.
        #[arg(long)]
        title: Option<String>,
    },
    /// Launch each scenario repeatedly and time it until its window shows (Windows only).
    Startup {
        #[command(flatten)]
        common: Common,
        #[arg(long, default_value_t = 10)]
        runs: u32,
        /// Runs before the measured ones; not recorded.
        #[arg(long, default_value_t = 1)]
        warmup: u32,
    },
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Args)]
struct Common {
    /// Scenario file (JSON); see crates/bench/scenarios.example.json.
    #[arg(long)]
    config: PathBuf,
    /// Run only this scenario; repeat for several. Default: all, in file order.
    #[arg(long = "scenario")]
    scenarios: Vec<String>,
    /// Results file; records are appended as JSON lines.
    #[arg(long)]
    out: PathBuf,
    /// Seconds to wait for a window, or for VS Code's timers.
    #[arg(long, default_value_t = 120)]
    timeout: u64,
    /// Seconds between runs.
    #[arg(long, default_value_t = 5)]
    cooldown: u64,
}

#[cfg(windows)]
impl Common {
    fn options(&self, runs: u32, warmup: u32) -> bench::run::Options {
        bench::run::Options {
            runs,
            warmup,
            timeout: Duration::from_secs(self.timeout),
            cooldown: Duration::from_secs(self.cooldown),
            out: self.out.clone(),
        }
    }

    fn scenarios(&self) -> Result<Vec<bench::scenario::Scenario>> {
        let config = bench::scenario::load(&self.config)?;
        Ok(bench::scenario::select(&config, &self.scenarios)?
            .into_iter()
            .cloned()
            .collect())
    }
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
        #[cfg(windows)]
        Command::Windows { title } => {
            for (pid, t) in bench::window::visible_windows() {
                if title.as_deref().is_none_or(|want| t.contains(want)) {
                    println!("{pid:>7}  {t}");
                }
            }
        }
        #[cfg(windows)]
        Command::Startup {
            common,
            runs,
            warmup,
        } => {
            let options = common.options(runs, warmup);
            for scenario in common.scenarios()? {
                bench::run::startup(&scenario, &options)?;
            }
        }
        #[cfg(not(windows))]
        Command::Windows { .. } | Command::Startup { .. } => {
            anyhow::bail!("this command runs on Windows only");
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
