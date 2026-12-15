//! One line of a results file (JSON Lines). Runs append records; `bench report` reads them.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::Path;

use anyhow::Context;
use serde::{Deserialize, Serialize};

use crate::procs::{CpuMs, Totals};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Record {
    Startup {
        scenario: String,
        run: u32,
        /// Spawn to the first visible window with the scenario's title.
        window_ms: u64,
        vscode_ellapsed_ms: Option<u64>,
    },
    Idle {
        scenario: String,
        run: u32,
        /// Length of the sampling window, first sample to last.
        window_ms: u64,
        samples: u32,
        /// Mean over the samples, Windows process tree.
        windows: Totals,
        /// Mean over the samples, WSL processes; `None` when nothing runs in WSL.
        wsl: Option<Totals>,
        /// Largest single sample of editor private memory, Windows plus WSL.
        editor_private_peak: u64,
        /// CPU spent during the window, Windows plus WSL.
        cpu: CpuMs,
    },
}

impl Record {
    pub fn scenario(&self) -> &str {
        match self {
            Record::Startup { scenario, .. } | Record::Idle { scenario, .. } => scenario,
        }
    }
}

pub fn append(path: &Path, record: &Record) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("cannot open {}", path.display()))?;
    writeln!(file, "{}", serde_json::to_string(record)?)?;
    Ok(())
}

pub fn parse(text: &str) -> anyhow::Result<Vec<Record>> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(i, line)| serde_json::from_str(line).with_context(|| format!("line {}", i + 1)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Record, append, parse};
    use crate::procs::{CpuMs, Totals};

    fn idle() -> Record {
        Record::Idle {
            scenario: "b".into(),
            run: 2,
            window_ms: 300_000,
            samples: 60,
            windows: Totals {
                editor_private: 5,
                ..Totals::default()
            },
            wsl: Some(Totals::default()),
            editor_private_peak: 7,
            cpu: CpuMs { editor: 1, ls: 2 },
        }
    }

    #[test]
    fn records_round_trip_through_a_file() {
        let path =
            std::env::temp_dir().join(format!("bench-record-test-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let startup = Record::Startup {
            scenario: "a".into(),
            run: 1,
            window_ms: 812,
            vscode_ellapsed_ms: None,
        };
        append(&path, &startup).unwrap();
        append(&path, &idle()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(
            text.lines().next().unwrap().contains(r#""kind":"startup""#),
            "{text}"
        );
        assert_eq!(parse(&text).unwrap(), [startup, idle()]);
        assert_eq!(idle().scenario(), "b");
    }

    #[test]
    fn a_bad_line_is_named() {
        let err = parse("\n{\"kind\":\"nope\"}\n").unwrap_err().to_string();
        assert!(err.contains("line 2"), "{err}");
    }
}
