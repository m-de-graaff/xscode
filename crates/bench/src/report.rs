//! Turns a results file into the Markdown table used in the design document.

use std::fmt::Write as _;

use crate::procs::mib;
use crate::record::Record;
use crate::stats::summarize;

const HEADER: &str = "| Scenario | Startup to window (ms) | VS Code startup (ms) | Editor idle memory (MiB) | Editor peak (MiB) | Language servers (MiB) | Editor idle CPU (% of a core) | Language servers CPU (% of a core) | Runs (startup / idle) |\n\
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n";

pub fn markdown(records: &[Record]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for r in records {
        if !names.contains(&r.scenario()) {
            names.push(r.scenario());
        }
    }
    let mut out = String::from(HEADER);
    for name in names {
        let mut window = Vec::new();
        let mut ellapsed = Vec::new();
        let mut memory = Vec::new();
        let mut peak = Vec::new();
        let mut servers = Vec::new();
        let mut cpu = Vec::new();
        let mut server_cpu = Vec::new();
        for r in records.iter().filter(|r| r.scenario() == name) {
            match r {
                Record::Startup {
                    window_ms,
                    vscode_ellapsed_ms,
                    ..
                } => {
                    window.push(*window_ms as f64);
                    if let Some(ms) = vscode_ellapsed_ms {
                        ellapsed.push(*ms as f64);
                    }
                }
                Record::Idle {
                    window_ms,
                    windows,
                    wsl,
                    editor_private_peak,
                    cpu: spent,
                    ..
                } => {
                    let wsl = wsl.unwrap_or_default();
                    memory.push(mib(windows.editor_private + wsl.editor_private));
                    servers.push(mib(windows.ls_private + wsl.ls_private));
                    peak.push(mib(*editor_private_peak));
                    let window_ms = (*window_ms).max(1) as f64;
                    cpu.push(spent.editor as f64 / window_ms * 100.0);
                    server_cpu.push(spent.ls as f64 / window_ms * 100.0);
                }
            }
        }
        let _ = writeln!(
            out,
            "| {name} | {} | {} | {} | {} | {} | {} | {} | {} / {} |",
            range(&window),
            median(&ellapsed, 0),
            median(&memory, 0),
            largest(&peak),
            median(&servers, 0),
            median(&cpu, 2),
            median(&server_cpu, 2),
            window.len(),
            memory.len(),
        );
    }
    out
}

const NONE: &str = "–";

fn range(values: &[f64]) -> String {
    summarize(values).map_or_else(
        || NONE.to_string(),
        |s| format!("{:.0} ({:.0}–{:.0})", s.median, s.min, s.max),
    )
}

fn median(values: &[f64], digits: usize) -> String {
    summarize(values).map_or_else(|| NONE.to_string(), |s| format!("{:.*}", digits, s.median))
}

fn largest(values: &[f64]) -> String {
    summarize(values).map_or_else(|| NONE.to_string(), |s| format!("{:.0}", s.max))
}

#[cfg(test)]
mod tests {
    use super::markdown;
    use crate::procs::{CpuMs, Totals};
    use crate::record::Record;

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn one_row_per_scenario_with_medians() {
        let startup = |scenario: &str, run, window_ms, ellapsed| Record::Startup {
            scenario: scenario.into(),
            run,
            window_ms,
            vscode_ellapsed_ms: ellapsed,
        };
        let records = [
            startup("a", 1, 800, Some(600)),
            startup("b", 1, 500, None),
            startup("a", 2, 1000, Some(700)),
            Record::Idle {
                scenario: "a".into(),
                run: 1,
                window_ms: 300_000,
                samples: 60,
                windows: Totals {
                    editor_private: 300 * MIB,
                    ls_private: 100 * MIB,
                    ..Totals::default()
                },
                wsl: Some(Totals {
                    editor_private: 100 * MIB,
                    ..Totals::default()
                }),
                editor_private_peak: 450 * MIB,
                cpu: CpuMs {
                    editor: 3000,
                    ls: 600,
                },
            },
        ];
        let table = markdown(&records);
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(
            lines[0],
            "| Scenario | Startup to window (ms) | VS Code startup (ms) | Editor idle memory (MiB) | Editor peak (MiB) | Language servers (MiB) | Editor idle CPU (% of a core) | Language servers CPU (% of a core) | Runs (startup / idle) |"
        );
        assert_eq!(
            lines[2],
            "| a | 900 (800–1000) | 650 | 400 | 450 | 100 | 1.00 | 0.20 | 2 / 1 |"
        );
        assert_eq!(
            lines[3],
            "| b | 500 (500–500) | – | – | – | – | – | – | 1 / 0 |"
        );
        assert_eq!(lines.len(), 4);
    }
}
