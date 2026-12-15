//! A snapshot of running processes with the numbers the benchmarks need.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::ops::Add;

use anyhow::Context;
use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, ThreadKind, UpdateKind};

use crate::classify::{Category, classify};

/// One process. Memory in bytes, CPU in milliseconds of CPU time since the process started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proc {
    pub pid: u32,
    pub parent: Option<u32>,
    pub name: String,
    /// Full path of the executable, or empty when the OS does not say.
    pub exe: String,
    pub cmd: String,
    /// Windows: private bytes (commit charge, `PrivateUsage`). Linux: proportional set size
    /// (PSS) from `/proc/<pid>/smaps_rollup`, which splits shared pages between their users.
    pub private_bytes: u64,
    /// Working set on Windows, RSS on Linux.
    pub resident_bytes: u64,
    pub cpu_ms: u64,
    /// Start time in seconds since the Unix epoch.
    pub start_secs: u64,
}

/// Every process the current user can see.
pub fn snapshot() -> anyhow::Result<Vec<Proc>> {
    let mut sys = System::new().context("cannot read the process list")?;
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_memory()
            .with_cpu()
            .with_exe(UpdateKind::Always)
            .with_cmd(UpdateKind::Always),
    );
    Ok(sys
        .processes()
        .values()
        // On Linux sysinfo also lists each thread, with its whole process's memory and command.
        .filter(|p| p.thread_kind() != Some(ThreadKind::Userland))
        .map(|p| {
            let pid = p.pid().as_u32();
            Proc {
                pid,
                parent: p.parent().map(|parent| parent.as_u32()),
                name: p.name().to_string_lossy().into_owned(),
                exe: p
                    .exe()
                    .map(|exe| exe.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                cmd: p
                    .cmd()
                    .iter()
                    .map(|arg| arg.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" "),
                private_bytes: private_bytes(pid, p),
                resident_bytes: p.memory(),
                cpu_ms: p.accumulated_cpu_time(),
                start_secs: p.start_time(),
            }
        })
        .collect())
}

#[cfg(windows)]
fn private_bytes(_pid: u32, p: &sysinfo::Process) -> u64 {
    // sysinfo 0.40 fills virtual_memory from PrivateUsage on Windows (src/windows/process.rs);
    // the live test checks that it grows with a real allocation.
    p.virtual_memory()
}

#[cfg(target_os = "linux")]
fn private_bytes(pid: u32, p: &sysinfo::Process) -> u64 {
    std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup"))
        .ok()
        .as_deref()
        .and_then(parse_pss_bytes)
        // Unreadable only for other users' processes, which the benchmarks never select.
        .unwrap_or_else(|| p.memory())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn private_bytes(_pid: u32, p: &sysinfo::Process) -> u64 {
    p.memory()
}

/// The `Pss:` line of `/proc/<pid>/smaps_rollup`, in bytes.
pub fn parse_pss_bytes(smaps_rollup: &str) -> Option<u64> {
    smaps_rollup.lines().find_map(|line| {
        let kb: u64 = line
            .strip_prefix("Pss:")?
            .trim()
            .strip_suffix("kB")?
            .trim()
            .parse()
            .ok()?;
        Some(kb * 1024)
    })
}

/// The roots that exist, and every process descended from them.
/// Removes the scenario's own path arguments from each command line, so a project at
/// `C:\src\rust-analyzer` does not make the editor's main process look like a language server.
pub fn without_args(mut procs: Vec<Proc>, args: &[String]) -> Vec<Proc> {
    for p in &mut procs {
        for arg in args.iter().filter(|arg| !arg.starts_with('-')) {
            p.cmd = p.cmd.replace(arg.as_str(), "");
        }
    }
    procs
}

/// A process counts as a child only if it started no earlier than its parent: Windows keeps a
/// process's parent id after the parent exits, and that id can be reused by a newer process.
pub fn descendants(procs: &[Proc], roots: &[u32]) -> Vec<Proc> {
    let started: HashMap<u32, u64> = procs.iter().map(|p| (p.pid, p.start_secs)).collect();
    let mut keep: HashSet<u32> = roots
        .iter()
        .copied()
        .filter(|root| procs.iter().any(|p| p.pid == *root))
        .collect();
    loop {
        let before = keep.len();
        for p in procs {
            if p.parent
                .is_some_and(|parent| keep.contains(&parent) && p.start_secs >= started[&parent])
            {
                keep.insert(p.pid);
            }
        }
        if keep.len() == before {
            break;
        }
    }
    procs
        .iter()
        .filter(|p| keep.contains(&p.pid))
        .cloned()
        .collect()
}

/// The processes whose command line contains `needle`, and their descendants, leaving out
/// `exclude`: the sampler, whose own command line contains the needle.
pub fn sample(procs: &[Proc], needle: &str, exclude: u32) -> Vec<Proc> {
    let roots: Vec<u32> = procs
        .iter()
        .filter(|p| p.pid != exclude && p.cmd.contains(needle))
        .map(|p| p.pid)
        .collect();
    descendants(procs, &roots)
        .into_iter()
        .filter(|p| p.pid != exclude)
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub editor_private: u64,
    pub ls_private: u64,
    pub editor_resident: u64,
    pub ls_resident: u64,
    pub processes: u32,
}

pub fn totals(procs: &[Proc]) -> Totals {
    let mut t = Totals::default();
    for p in procs {
        match classify(&p.cmd) {
            Category::Editor => {
                t.editor_private += p.private_bytes;
                t.editor_resident += p.resident_bytes;
            }
            Category::LanguageServer => {
                t.ls_private += p.private_bytes;
                t.ls_resident += p.resident_bytes;
            }
        }
        t.processes += 1;
    }
    t
}

/// Field-by-field average of several samples.
pub fn mean(samples: &[Totals]) -> Totals {
    let Some(n) = u64::try_from(samples.len()).ok().filter(|n| *n > 0) else {
        return Totals::default();
    };
    let avg = |field: fn(&Totals) -> u64| samples.iter().map(field).sum::<u64>() / n;
    Totals {
        editor_private: avg(|t| t.editor_private),
        ls_private: avg(|t| t.ls_private),
        editor_resident: avg(|t| t.editor_resident),
        ls_resident: avg(|t| t.ls_resident),
        processes: u32::try_from(avg(|t| u64::from(t.processes))).unwrap_or(u32::MAX),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuMs {
    pub editor: u64,
    pub ls: u64,
}

impl Add for CpuMs {
    type Output = CpuMs;
    fn add(self, other: CpuMs) -> CpuMs {
        CpuMs {
            editor: self.editor + other.editor,
            ls: self.ls + other.ls,
        }
    }
}

/// CPU time spent between two snapshots. A process that started in between counts in full; one
/// that exited in between is lost, which undercounts short-lived helpers.
pub fn cpu_delta(start: &[Proc], end: &[Proc]) -> CpuMs {
    let before: HashMap<u32, u64> = start.iter().map(|p| (p.pid, p.cpu_ms)).collect();
    let mut spent = CpuMs::default();
    for p in end {
        let ms = p
            .cpu_ms
            .saturating_sub(before.get(&p.pid).copied().unwrap_or(0));
        match classify(&p.cmd) {
            Category::Editor => spent.editor += ms,
            Category::LanguageServer => spent.ls += ms,
        }
    }
    spent
}

pub fn mib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// One line per process, largest private memory first, for reading by eye.
pub fn table(procs: &[Proc]) -> String {
    let mut sorted: Vec<&Proc> = procs.iter().collect();
    sorted.sort_by_key(|p| std::cmp::Reverse(p.private_bytes));
    let mut out = String::from("    pid  category         private MiB  command\n");
    for p in sorted {
        let category = match classify(&p.cmd) {
            Category::Editor => "editor",
            Category::LanguageServer => "language-server",
        };
        let cmd: String = p.cmd.chars().take(140).collect();
        let _ = writeln!(
            out,
            "{:>7}  {category:<15}  {:>11.1}  {cmd}",
            p.pid,
            mib(p.private_bytes)
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn p(pid: u32, parent: Option<u32>, cmd: &str, private_bytes: u64, cpu_ms: u64) -> Proc {
        Proc {
            pid,
            parent,
            name: String::new(),
            exe: String::new(),
            cmd: cmd.to_string(),
            private_bytes,
            resident_bytes: private_bytes * 2,
            cpu_ms,
            start_secs: 100,
        }
    }

    fn pids(procs: &[Proc]) -> Vec<u32> {
        let mut pids: Vec<u32> = procs.iter().map(|p| p.pid).collect();
        pids.sort_unstable();
        pids
    }

    #[test]
    fn descendants_follow_parents_at_any_depth() {
        let procs = [
            p(5, Some(3), "grandchild", 0, 0),
            p(1, None, "root", 0, 0),
            p(2, Some(1), "child", 0, 0),
            p(3, Some(2), "child of child", 0, 0),
            p(4, Some(9), "unrelated", 0, 0),
        ];
        assert_eq!(pids(&descendants(&procs, &[1])), [1, 2, 3, 5]);
        assert_eq!(pids(&descendants(&procs, &[42])), Vec::<u32>::new());
    }

    #[test]
    fn a_reused_parent_pid_does_not_adopt_older_processes() {
        // Process 7 was started by a process that has exited; Windows still lists its old parent
        // id, 2, which now belongs to a newer process in the tree.
        let mut older = p(7, Some(2), "unrelated", 0, 0);
        older.start_secs = 50;
        let procs = [
            p(1, None, "root", 0, 0),
            p(2, Some(1), "child", 0, 0),
            older,
        ];
        assert_eq!(pids(&descendants(&procs, &[1])), [1, 2]);
    }

    #[test]
    fn scenario_paths_do_not_make_the_editor_a_language_server() {
        let args = [
            "--user-data-dir".to_string(),
            r"D:\bench\profiles\bare\user-data".to_string(),
            r"C:\src\rust-analyzer".to_string(),
        ];
        let editor = p(
            1,
            None,
            r"D:\bench\vscode\Code.exe --user-data-dir D:\bench\profiles\bare\user-data C:\src\rust-analyzer",
            10,
            0,
        );
        let server = p(2, Some(1), r"C:\tools\rust-analyzer.exe", 20, 0);
        let t = totals(&without_args(vec![editor, server], &args));
        assert_eq!((t.editor_private, t.ls_private), (10, 20));
    }

    #[test]
    fn sample_takes_matches_and_their_children_but_not_the_sampler() {
        let procs = [
            p(
                10,
                Some(1),
                "node /home/u/.vscode-server/bin/x/out/server-main.js",
                0,
                0,
            ),
            p(11, Some(10), "node tsserver.js", 0, 0),
            p(12, Some(1), "bash", 0, 0),
            p(99, Some(1), "bench sample --matches .vscode-server/", 0, 0),
        ];
        assert_eq!(pids(&sample(&procs, ".vscode-server/", 99)), [10, 11]);
    }

    #[test]
    fn pss_comes_from_the_pss_line_only() {
        let rollup = "55d0c0000000-7ffd00000000 ---p 00000000 00:00 0  [rollup]\n\
                      Rss:              204800 kB\n\
                      Pss:              150016 kB\n\
                      Pss_Anon:         120000 kB\n";
        assert_eq!(parse_pss_bytes(rollup), Some(150_016 * 1024));
        assert_eq!(parse_pss_bytes("Rss: 1 kB\n"), None);
    }

    #[test]
    fn totals_split_editor_and_language_servers() {
        let procs = [
            p(1, None, "Code.exe", 300, 0),
            p(2, Some(1), "node tsserver.js", 100, 0),
        ];
        assert_eq!(
            totals(&procs),
            Totals {
                editor_private: 300,
                ls_private: 100,
                editor_resident: 600,
                ls_resident: 200,
                processes: 2
            }
        );
    }

    #[test]
    fn mean_averages_each_field() {
        let a = Totals {
            editor_private: 100,
            ls_private: 10,
            editor_resident: 0,
            ls_resident: 0,
            processes: 2,
        };
        let b = Totals {
            editor_private: 300,
            ls_private: 30,
            editor_resident: 0,
            ls_resident: 0,
            processes: 4,
        };
        let m = mean(&[a, b]);
        assert_eq!((m.editor_private, m.ls_private, m.processes), (200, 20, 3));
        assert_eq!(mean(&[]), Totals::default());
    }

    #[test]
    fn cpu_delta_counts_new_processes_in_full() {
        let start = [
            p(1, None, "Code.exe", 0, 100),
            p(2, Some(1), "tsserver.js", 0, 50),
        ];
        let end = [
            p(1, None, "Code.exe", 0, 400),
            p(2, Some(1), "tsserver.js", 0, 80),
            p(3, Some(1), "Code.exe --type=gpu-process", 0, 30),
        ];
        assert_eq!(
            cpu_delta(&start, &end),
            CpuMs {
                editor: 330,
                ls: 30
            }
        );
        assert_eq!(
            CpuMs { editor: 1, ls: 2 } + CpuMs { editor: 10, ls: 20 },
            CpuMs { editor: 11, ls: 22 }
        );
    }

    #[test]
    fn table_lists_largest_first_with_categories() {
        let procs = [
            p(1, None, "Code.exe", 1024 * 1024, 0),
            p(2, Some(1), "node tsserver.js", 3 * 1024 * 1024, 0),
        ];
        let table = table(&procs);
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(
            lines[1].contains("language-server") && lines[1].contains("3.0"),
            "{table}"
        );
        assert!(
            lines[2].contains("editor") && lines[2].contains("1.0"),
            "{table}"
        );
    }

    #[test]
    fn snapshot_sees_this_process_allocate_and_spend_cpu() {
        let me = std::process::id();
        let find = || {
            snapshot()
                .unwrap()
                .into_iter()
                .find(|p| p.pid == me)
                .expect("own process listed")
        };
        let before = find();

        let mut block = vec![0u8; 256 * 1024 * 1024];
        for i in (0..block.len()).step_by(4096) {
            block[i] = 1;
        }
        let started = Instant::now();
        let mut x = 1u64;
        while started.elapsed() < Duration::from_millis(1000) {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        }
        std::hint::black_box(x);

        let after = find();
        std::hint::black_box(&block);
        assert!(
            after.private_bytes >= before.private_bytes + 200 * 1024 * 1024,
            "private {} -> {}",
            before.private_bytes,
            after.private_bytes
        );
        assert!(
            after.cpu_ms >= before.cpu_ms + 300,
            "cpu {} -> {}",
            before.cpu_ms,
            after.cpu_ms
        );
        assert!(after.cmd.contains("bench"), "{}", after.cmd);
        assert!(!after.exe.is_empty());
    }
}

#[cfg(all(test, target_os = "linux"))]
mod linux_tests {
    use std::time::Duration;

    use super::snapshot;

    /// sysinfo lists every Linux thread as a process too, with the whole process's memory.
    /// Counting those would multiply a process's memory by its thread count.
    #[test]
    fn threads_are_not_listed_as_processes() {
        let threads: Vec<_> = (0..3)
            .map(|_| std::thread::spawn(|| std::thread::sleep(Duration::from_secs(2))))
            .collect();
        std::thread::sleep(Duration::from_millis(200));
        let procs = snapshot().unwrap();
        let me = procs
            .iter()
            .find(|p| p.pid == std::process::id())
            .expect("own process listed");
        let copies = procs.iter().filter(|p| p.cmd == me.cmd).count();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(copies, 1, "this process is listed {copies} times");
    }
}
