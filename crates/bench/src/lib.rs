//! Whole-app benchmarks: startup time, idle memory and idle CPU of an editor and the processes
//! it starts, on Windows and inside WSL. See docs/reference/benchmarks.md.

pub mod classify;
pub mod procs;
pub mod record;
pub mod report;
#[cfg(windows)]
pub mod run;
pub mod scenario;
pub mod stats;
pub mod vscode;
#[cfg(windows)]
pub mod window;
