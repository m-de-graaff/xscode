// Release builds are GUI programs: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::OsString;
use std::path::PathBuf;

fn main() {
    ui::run(parse_args(std::env::args_os().skip(1)));
}

/// `--user-data-dir <dir>` keeps state in `<dir>` instead of `%LOCALAPPDATA%\xscode`, as in
/// VS Code. Other arguments are ignored until the app opens folders.
fn parse_args(args: impl IntoIterator<Item = OsString>) -> ui::RunOptions {
    let mut options = ui::RunOptions::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--user-data-dir" {
            options.user_data_dir = args.next().map(PathBuf::from);
        }
    }
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> ui::RunOptions {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_use_the_default_folder() {
        assert_eq!(parse(&[]), ui::RunOptions::default());
    }

    #[test]
    fn user_data_dir_is_taken_from_the_next_argument() {
        let options = parse(&["--user-data-dir", r"D:\bench\profiles\xscode", "ignored"]);
        assert_eq!(
            options.user_data_dir,
            Some(PathBuf::from(r"D:\bench\profiles\xscode"))
        );
    }

    #[test]
    fn a_trailing_flag_without_a_value_is_ignored() {
        assert_eq!(parse(&["--user-data-dir"]).user_data_dir, None);
    }
}
