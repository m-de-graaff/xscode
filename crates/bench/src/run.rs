//! Launches an editor, times it, samples it and stops it. Windows only: the editors under test
//! are Windows GUI programs. The WSL side is sampled by running `bench sample` in the distro.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use crate::procs::{self, Proc};
use crate::record::{self, Record};
use crate::scenario::{Scenario, Wsl};
use crate::{vscode, window};

pub struct Options {
    pub runs: u32,
    /// Runs before the measured ones; not recorded.
    pub warmup: u32,
    /// Longest wait for a window, or for VS Code's timers.
    pub timeout: Duration,
    /// Pause between runs.
    pub cooldown: Duration,
    /// Results file; records are appended.
    pub out: PathBuf,
}

struct Launched {
    child: Child,
    started: Instant,
    timers: Option<PathBuf>,
}

pub fn startup(s: &Scenario, o: &Options) -> Result<()> {
    for i in 0..o.warmup + o.runs {
        let mut launched = launch(s, s.vscode_timers)?;
        let measured = measure_startup(s, &mut launched, o.timeout);
        stop(s, &mut launched)?;
        let (window, ellapsed) = measured?;
        let window_ms = millis(window);
        if i < o.warmup {
            eprintln!("{} warm-up {}: window {window_ms} ms", s.name, i + 1);
        } else {
            let run = i - o.warmup + 1;
            let rec = Record::Startup {
                scenario: s.name.clone(),
                run,
                window_ms,
                vscode_ellapsed_ms: ellapsed,
            };
            record::append(&o.out, &rec)?;
            eprintln!(
                "{} startup {run}/{}: window {window_ms} ms, VS Code {ellapsed:?} ms",
                s.name, o.runs
            );
        }
        sleep(o.cooldown);
    }
    Ok(())
}

fn measure_startup(
    s: &Scenario,
    l: &mut Launched,
    timeout: Duration,
) -> Result<(Duration, Option<u64>)> {
    let window = wait_for_window(s, l, timeout)?;
    let ellapsed = match &l.timers {
        Some(path) => Some(wait_for_timers(path, timeout)?),
        None => None,
    };
    Ok((window, ellapsed))
}

/// `timers` passes VS Code's `--prof-append-timers`, which makes VS Code exit once it has written
/// them (startupTimings.ts), so only startup runs may ask for it.
fn launch(s: &Scenario, timers: bool) -> Result<Launched> {
    let before = procs::snapshot()?;
    if let Some(p) = running(&before, &s.exe)?.first() {
        bail!(
            "{} is already running (pid {}); close it first",
            s.exe.display(),
            p.pid
        );
    }
    if let Some(wsl) = &s.wsl {
        for script in &wsl.before {
            wsl_bash(wsl, script)?;
        }
    }
    let mut cmd = Command::new(&s.exe);
    cmd.args(&s.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let timers = if timers {
        let path = std::env::temp_dir().join(format!("bench-timers-{}.txt", std::process::id()));
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(e).with_context(|| format!("cannot remove {}", path.display()));
            }
            _ => {}
        }
        cmd.arg("--prof-append-timers").arg(&path);
        Some(path)
    } else {
        None
    };
    let started = Instant::now();
    let child = cmd
        .spawn()
        .with_context(|| format!("cannot start {}", s.exe.display()))?;
    Ok(Launched {
        child,
        started,
        timers,
    })
}

fn wait_for_window(s: &Scenario, l: &mut Launched, timeout: Duration) -> Result<Duration> {
    let root = l.child.id();
    // Owners of matching windows already seen outside the tree: another program's window can
    // match the title too, and a full snapshot on every poll would delay detection.
    let mut outside = HashSet::new();
    loop {
        let elapsed = l.started.elapsed();
        if elapsed > timeout {
            bail!("no visible window titled '{}' after {timeout:?}", s.title);
        }
        if let Some(status) = l.child.try_wait()? {
            bail!(
                "{} exited ({status}) before opening a window",
                s.exe.display()
            );
        }
        let owners: Vec<u32> = window::visible_windows()
            .into_iter()
            .filter(|(pid, title)| title.contains(&s.title) && !outside.contains(pid))
            .map(|(pid, _)| pid)
            .collect();
        if !owners.is_empty() {
            let tree = procs::descendants(&procs::snapshot()?, &[root]);
            if tree.iter().any(|p| owners.contains(&p.pid)) {
                return Ok(elapsed);
            }
            outside.extend(owners);
        }
        sleep(Duration::from_millis(10));
    }
}

fn wait_for_timers(path: &Path, timeout: Duration) -> Result<u64> {
    let started = Instant::now();
    loop {
        let text = std::fs::read_to_string(path).ok();
        if let Some(ms) = text.as_deref().and_then(vscode::ellapsed_ms) {
            return Ok(ms);
        }
        if started.elapsed() > timeout {
            bail!(
                "VS Code wrote no startup timers to {} within {timeout:?}",
                path.display()
            );
        }
        sleep(Duration::from_millis(250));
    }
}

fn stop(s: &Scenario, l: &mut Launched) -> Result<()> {
    let root = l.child.id().to_string();
    // /T ends the whole tree. It fails harmlessly when the root has already exited.
    let _ = Command::new("taskkill")
        .args(["/PID", root.as_str(), "/T", "/F"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    l.child.wait().context("waiting for the editor to exit")?;
    // A child whose parent exited earlier is no longer in the tree; find it by its exe.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let now = procs::snapshot()?;
        let left = running(&now, &s.exe)?;
        if left.is_empty() {
            break;
        }
        if Instant::now() > deadline {
            bail!("{} processes of {} survived", left.len(), s.exe.display());
        }
        for p in left {
            let _ = Command::new("taskkill")
                .args(["/PID", p.pid.to_string().as_str(), "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        sleep(Duration::from_millis(200));
    }
    if let Some(wsl) = &s.wsl {
        for script in &wsl.after {
            wsl_bash(wsl, script)?;
        }
    }
    Ok(())
}

/// Matches by the canonical path, so `D:/bench/Code.exe` in a scenario still finds `D:\bench\Code.exe`.
fn running<'a>(procs: &'a [Proc], exe: &Path) -> Result<Vec<&'a Proc>> {
    let canonical = std::fs::canonicalize(exe)
        .with_context(|| format!("cannot find the editor at {}", exe.display()))?;
    let canonical = canonical.to_string_lossy();
    let exe = canonical.strip_prefix(r"\\?\").unwrap_or(&canonical);
    Ok(procs
        .iter()
        .filter(|p| p.exe.eq_ignore_ascii_case(exe))
        .collect())
}

/// `--exec` keeps wsl.exe from re-parsing the script through the default shell.
fn wsl_bash(wsl: &Wsl, script: &str) -> Result<()> {
    let out = Command::new("wsl.exe")
        .args(["-d", wsl.distro.as_str(), "--exec", "bash", "-lc", script])
        .output()
        .context("cannot run wsl.exe")?;
    if !out.status.success() {
        bail!(
            "`{script}` failed in {}: {}",
            wsl.distro,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

pub struct IdleOptions {
    /// Wait after the window shows, so startup work (indexing, extension activation) is over.
    pub settle: Duration,
    /// How long to sample for.
    pub window: Duration,
    /// Time between samples.
    pub interval: Duration,
}

pub fn idle(s: &Scenario, o: &Options, i: &IdleOptions) -> Result<()> {
    for n in 0..o.warmup + o.runs {
        let run = (n + 1).saturating_sub(o.warmup);
        let mut launched = launch(s, false)?;
        let measured = measure_idle(s, &mut launched, o.timeout, i, run);
        stop(s, &mut launched)?;
        let rec = measured?;
        if n < o.warmup {
            eprintln!("{} idle warm-up {} done", s.name, n + 1);
        } else {
            record::append(&o.out, &rec)?;
            eprintln!("{} idle {run}/{}: {rec:?}", s.name, o.runs);
        }
        sleep(o.cooldown);
    }
    Ok(())
}

struct Sample {
    windows: Vec<Proc>,
    wsl: Vec<Proc>,
}

fn take(s: &Scenario, root: u32) -> Result<Sample> {
    let windows = procs::without_args(procs::descendants(&procs::snapshot()?, &[root]), &s.args);
    if windows.is_empty() {
        bail!("{} exited during the idle measurement", s.exe.display());
    }
    let wsl = match &s.wsl {
        Some(w) => wsl_sample(w)?,
        None => Vec::new(),
    };
    Ok(Sample { windows, wsl })
}

fn measure_idle(
    s: &Scenario,
    l: &mut Launched,
    timeout: Duration,
    i: &IdleOptions,
    run: u32,
) -> Result<Record> {
    wait_for_window(s, l, timeout)?;
    sleep(i.settle);
    let root = l.child.id();
    let first = take(s, root)?;
    let started = Instant::now();
    let mut windows = vec![procs::totals(&first.windows)];
    let mut wsl = vec![procs::totals(&first.wsl)];
    let mut last = None;
    while started.elapsed() < i.window {
        sleep(i.interval);
        let sample = take(s, root)?;
        windows.push(procs::totals(&sample.windows));
        wsl.push(procs::totals(&sample.wsl));
        last = Some(sample);
    }
    let window_ms = millis(started.elapsed());
    let last = last.context("the idle window is shorter than one interval")?;
    let cpu =
        procs::cpu_delta(&first.windows, &last.windows) + procs::cpu_delta(&first.wsl, &last.wsl);
    let editor_private_peak = windows
        .iter()
        .zip(&wsl)
        .map(|(w, l)| w.editor_private + l.editor_private)
        .max()
        .unwrap_or(0);
    Ok(Record::Idle {
        scenario: s.name.clone(),
        run,
        window_ms,
        samples: u32::try_from(windows.len()).unwrap_or(u32::MAX),
        windows: procs::mean(&windows),
        wsl: s.wsl.as_ref().map(|_| procs::mean(&wsl)),
        editor_private_peak,
        cpu,
    })
}

/// Runs `bench sample` inside the distro and reads its JSON.
fn wsl_sample(w: &Wsl) -> Result<Vec<Proc>> {
    let out = Command::new("wsl.exe")
        .args([
            "-d",
            w.distro.as_str(),
            "--exec",
            w.sampler.as_str(),
            "sample",
            "--matches",
            w.matches.as_str(),
        ])
        .output()
        .context("cannot run wsl.exe")?;
    if !out.status.success() {
        bail!(
            "the WSL sampler failed in {}: {}",
            w.distro,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    serde_json::from_slice(&out.stdout).context("the WSL sampler did not print process JSON")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_matches_the_exe_however_the_scenario_spells_it() {
        let exe = std::env::current_exe().unwrap();
        let me = Proc {
            pid: 1,
            parent: None,
            name: String::new(),
            exe: exe.to_string_lossy().into_owned(),
            cmd: String::new(),
            private_bytes: 0,
            resident_bytes: 0,
            cpu_ms: 0,
            start_secs: 0,
        };
        let forward = PathBuf::from(exe.to_string_lossy().replace('\\', "/"));
        assert_eq!(
            running(std::slice::from_ref(&me), &forward).unwrap().len(),
            1
        );
        assert!(running(&[me], Path::new("C:/no/such/editor.exe")).is_err());
    }
}
