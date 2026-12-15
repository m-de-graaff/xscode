//! Whole-app benchmarks: startup time, idle memory and idle CPU of an editor and the processes
//! it starts, on Windows and inside WSL. See docs/reference/benchmarks.md.

pub mod classify;
pub mod procs;
pub mod stats;
