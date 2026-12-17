// Release builds are GUI programs: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, PartialEq)]
struct Args {
    user_data_dir: Option<PathBuf>,
    file: Option<PathBuf>,
}

fn main() {
    let args = parse_args(std::env::args_os().skip(1));
    ui::run(ui::RunOptions {
        user_data_dir: args.user_data_dir,
        text: args.file.as_deref().and_then(read_text),
        ..Default::default()
    });
}

/// `--user-data-dir <dir>` keeps state in `<dir>` instead of `%LOCALAPPDATA%\xscode`, as in
/// VS Code. The first argument that is not a flag is the file to show.
fn parse_args(args: impl IntoIterator<Item = OsString>) -> Args {
    let mut parsed = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--user-data-dir" {
            parsed.user_data_dir = args.next().map(PathBuf::from);
        } else if parsed.file.is_none() && !arg.to_string_lossy().starts_with('-') {
            parsed.file = Some(PathBuf::from(arg));
        }
    }
    parsed
}

/// Stand-in until P09 opens files through the `Backend` trait: UTF-8 only, read before the window
/// opens.
fn read_text(path: &Path) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(err) => {
            eprintln!("could not read {}: {err}", path.display());
            None
        }
    }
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
    fn unknown_flags_are_not_files() {
        assert_eq!(parse(&["--wait"]).file, None);
        assert_eq!(
            parse(&["-n", "main.rs"]).file,
            Some(PathBuf::from("main.rs"))
        );
    }

    #[test]
    fn a_missing_file_gives_no_text() {
        assert_eq!(read_text(std::path::Path::new("no-such-file.txt")), None);
    }
}
