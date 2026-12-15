//! VS Code's own startup number, from `--prof-append-timers <file>`.
//! Upstream (1.150.0): src/vs/workbench/contrib/performance/electron-browser/startupTimings.ts
//! appends one tab-separated line per start; field 1 is `ellapsed`, the milliseconds from
//! `code/didStartMain` to `code/didStartWorkbench` (src/vs/workbench/services/timer/browser/timerService.ts).

/// VS Code's `ellapsed` from the last complete line of a timers file, rounded to whole
/// milliseconds. A line without its newline may still be being written, so it is ignored.
pub fn ellapsed_ms(timers_file: &str) -> Option<u64> {
    let complete = &timers_file[..timers_file.rfind('\n')?];
    let line = complete
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())?;
    let ms: f64 = line.split('\t').next()?.trim().parse().ok()?;
    (ms.is_finite() && ms >= 0.0).then_some(ms.round() as u64)
}

#[cfg(test)]
mod tests {
    use super::ellapsed_ms;

    #[test]
    fn reads_the_first_field_of_the_last_line() {
        let file = "900\tCode\tc1c08d4bc3\ts1\tstandard_start\t0090ms\n\
                    1234.4\tCode\tc1c08d4bc3\ts2\tstandard_start\t0091ms\tusedHeapSize: 30\n\n";
        assert_eq!(ellapsed_ms(file), Some(1234));
    }

    #[test]
    fn a_line_still_being_written_is_ignored() {
        assert_eq!(ellapsed_ms("12"), None);
        assert_eq!(ellapsed_ms("1234.4\tCode\tc1c08d4bc3\n12"), Some(1234));
    }

    #[test]
    fn nothing_written_yet_is_none() {
        assert_eq!(ellapsed_ms(""), None);
        assert_eq!(ellapsed_ms("Code\tc1c08d4bc3\n"), None);
    }
}
