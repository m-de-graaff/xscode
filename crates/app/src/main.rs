// Release builds are GUI programs: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use backend::wsl::WslPath;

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
        Some(path) if is_folder(&path) => (Some(path), None),
        path => (None, path),
    };
    let options = ui::RunOptions {
        user_data_dir: args.user_data_dir.and_then(absolute),
        file,
        folder,
        ..Default::default()
    };
    ui::run(Arc::new(agent::places()), options);
}

/// Looking into a WSL distro would start it before there is a window. So a path there is guessed
/// from its name, as `doResolveRemotePath` does in VS Code 1.150.0's `windowsMainService.ts` (MIT,
/// Copyright (c) Microsoft Corporation): a name with a `.` is a file, unless a `/` follows it.
fn is_folder(path: &Path) -> bool {
    let Some(WslPath { path: inside, .. }) = WslPath::parse(path) else {
        return path.is_dir();
    };
    let text = path.to_string_lossy();
    let name = inside.rsplit('/').next().unwrap_or_default();
    text.ends_with(['/', '\\']) || !name.contains('.')
}

/// A file dialog can change the current folder, and both paths are used after that too. Only an
/// empty path has no absolute one.
fn absolute(path: PathBuf) -> Option<PathBuf> {
    let path = std::path::absolute(path).ok()?;
    Some(backend::wsl::usual(&path))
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
    #[cfg(windows)]
    fn a_path_in_a_distro_is_guessed_from_its_name() {
        let guess = |path: &str| is_folder(&absolute(path.into()).unwrap());
        for folder in [
            "",
            r"\",
            r"\home\me\project",
            r"\home\me\.config\",
            r"\home\me/a.b/",
        ] {
            let path = format!(r"\\wsl.localhost\no-such-distro{folder}");
            assert!(guess(&path), "{path}");
        }
        assert!(!guess(r"\\wsl.localhost\no-such-distro\home\me\main.rs"));
        assert!(guess(env!("CARGO_MANIFEST_DIR")));
        assert!(!guess(concat!(env!("CARGO_MANIFEST_DIR"), r"\Cargo.toml")));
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
