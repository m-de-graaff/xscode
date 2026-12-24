// Release builds are GUI programs: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Default, PartialEq)]
struct Args {
    user_data_dir: Option<PathBuf>,
    file: Option<PathBuf>,
    check_wsl: Option<String>,
}

fn main() {
    let args = parse_args(std::env::args_os().skip(1));
    if let Some(distro) = args.check_wsl {
        std::process::exit(agent::check_wsl(&distro));
    }
    // A folder on the command line opens as the workspace, as `code <folder>` does.
    let path = args.file.and_then(absolute);
    let (folder, file) = match path {
        Some(path) if path.is_dir() => (Some(path), None),
        path => (None, path),
    };
    let options = ui::RunOptions {
        user_data_dir: args.user_data_dir.and_then(absolute),
        file,
        folder,
        ..Default::default()
    };
    ui::run(Arc::new(backend::LocalBackend), options);
}

/// A file dialog can change the current folder, and both paths are used after that too. Only an
/// empty path has no absolute one.
fn absolute(path: PathBuf) -> Option<PathBuf> {
    std::path::absolute(path).ok()
}

/// `--user-data-dir <dir>` keeps state in `<dir>` instead of `%LOCALAPPDATA%\xscode`, as in
/// VS Code. `--check-wsl <distro>` connects to the agent in that distro, says so and stops, without a
/// window: for `scripts/check-wsl-agent.ps1`. The first argument that is not a flag is the file or folder to show.
fn parse_args(args: impl IntoIterator<Item = OsString>) -> Args {
    let mut parsed = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--user-data-dir" {
            parsed.user_data_dir = args.next().map(PathBuf::from);
        } else if arg == "--check-wsl" {
            parsed.check_wsl = args
                .next()
                .map(|distro| distro.to_string_lossy().into_owned());
        } else if parsed.file.is_none() && !arg.to_string_lossy().starts_with('-') {
            parsed.file = Some(PathBuf::from(arg));
        }
    }
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Args {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_use_the_default_folder() {
        assert_eq!(parse(&[]), Args::default());
    }

    #[test]
    fn user_data_dir_is_taken_from_the_next_argument() {
        let args = parse(&["--user-data-dir", r"D:\bench\profiles\xscode", "main.rs"]);
        assert_eq!(
            args.user_data_dir,
            Some(PathBuf::from(r"D:\bench\profiles\xscode"))
        );
        assert_eq!(args.file, Some(PathBuf::from("main.rs")));
    }

    #[test]
    fn a_trailing_flag_without_a_value_is_ignored() {
        assert_eq!(parse(&["--user-data-dir"]).user_data_dir, None);
    }

    #[test]
    fn check_wsl_takes_the_distro() {
        let args = parse(&["--check-wsl", "Ubuntu-24.04"]);
        assert_eq!(args.check_wsl.as_deref(), Some("Ubuntu-24.04"));
        assert_eq!(args.file, None);
    }

    #[test]
    fn unknown_flags_are_not_files() {
        assert_eq!(parse(&["--wait"]).file, None);
        assert_eq!(
            parse(&["-n", "main.rs"]).file,
            Some(PathBuf::from("main.rs"))
        );
    }
}
