//! The scenario file: which editor to launch, how, and what its window title will contain.
//! Real scenario files hold local paths, so they live outside the repo (docs/reference/benchmarks.md).

use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub scenarios: Vec<Scenario>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    /// `<project>/<setup>`, for example `obscope/bare`. Names rows in the report.
    pub name: String,
    /// Launched directly, never through a `.cmd` wrapper, so the window's owner is in its tree.
    pub exe: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    /// Text the main window's title contains once the project is open.
    pub title: String,
    /// Pass `--prof-append-timers` and record VS Code's own startup number.
    #[serde(default)]
    pub vscode_timers: bool,
    /// Set when part of the editor runs in WSL.
    pub wsl: Option<Wsl>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wsl {
    pub distro: String,
    /// Linux path of the musl `bench` binary inside the distro.
    pub sampler: String,
    /// Passed to `bench sample --matches` inside the distro.
    pub matches: String,
    /// `bash -lc` scripts run in the distro before each launch.
    #[serde(default)]
    pub before: Vec<String>,
    /// `bash -lc` scripts run in the distro after each stop.
    #[serde(default)]
    pub after: Vec<String>,
}

pub fn load(path: &Path) -> anyhow::Result<Config> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    parse(&text).with_context(|| format!("{} is not a valid scenario file", path.display()))
}

pub fn parse(text: &str) -> anyhow::Result<Config> {
    Ok(serde_json::from_str(text)?)
}

/// The named scenarios in the order given, or all of them when no names are given.
pub fn select<'a>(config: &'a Config, names: &[String]) -> anyhow::Result<Vec<&'a Scenario>> {
    if names.is_empty() {
        return Ok(config.scenarios.iter().collect());
    }
    names
        .iter()
        .map(|name| {
            config
                .scenarios
                .iter()
                .find(|s| &s.name == name)
                .ok_or_else(|| {
                    let known: Vec<&str> =
                        config.scenarios.iter().map(|s| s.name.as_str()).collect();
                    anyhow!("no scenario named '{name}'; known: {}", known.join(", "))
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{parse, select};

    #[test]
    fn the_example_parses() {
        let config = parse(include_str!("../scenarios.example.json")).unwrap();
        let names: Vec<&str> = config.scenarios.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            ["xscode-app", "local-project/bare", "wsl-project/bare"]
        );
        assert!(config.scenarios[1].vscode_timers);
        let wsl = config.scenarios[2].wsl.as_ref().unwrap();
        assert_eq!(wsl.distro, "Ubuntu-26.04");
        assert_eq!(wsl.before.len(), 2);
        // The app keeps its state in a folder of its own, never the real one.
        assert_eq!(
            config.scenarios[0].args,
            ["--user-data-dir", r"D:\bench\profiles\xscode\user-data"]
        );
        assert!(config.scenarios[0].wsl.is_none());
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let err = parse(r#"{"scenarios":[{"name":"a","exe":"a.exe","title":"a","tittle":"x"}]}"#);
        assert!(err.is_err());
    }

    #[test]
    fn select_picks_by_name_or_takes_all() {
        let config = parse(
            r#"{"scenarios":[{"name":"a","exe":"a.exe","title":"a"},{"name":"b","exe":"b.exe","title":"b"}]}"#,
        )
        .unwrap();
        assert_eq!(select(&config, &[]).unwrap().len(), 2);
        assert_eq!(select(&config, &["b".to_string()]).unwrap()[0].name, "b");
        let err = select(&config, &["c".to_string()]).unwrap_err().to_string();
        assert!(err.contains("'c'") && err.contains("a, b"), "{err}");
    }
}
