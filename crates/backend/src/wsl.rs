//! How the app writes the paths of a WSL distro: as Windows does, `\\wsl.localhost\<distro>\home\me`
//! for `/home/me`. So a path says by itself where it is, file dialogs and Explorer know it, and
//! nothing else in the app has to. The files are never read through it: [`crate::RemoteBackend`]
//! gives the agent in the distro the path of Linux.
//!
//! Linux allows characters in names that Windows does not. They are written as WSL itself writes
//! them, as the character 0xF000 further on.

use std::path::{Path, PathBuf};

const ROOTS: [&str; 2] = [r"\\wsl.localhost\", r"\\wsl$\"];

/// What Windows does not allow in a name, besides the control characters. `/` is in no name.
const FORBIDDEN: [char; 8] = ['\\', ':', '*', '?', '"', '<', '>', '|'];
const SHIFT: u32 = 0xF000;

/// A path in a distro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WslPath {
    pub distro: String,
    /// The path in Linux.
    pub path: String,
}

impl WslPath {
    /// `None` for a path that is not in a distro, and for one that is not Unicode.
    pub fn parse(path: &Path) -> Option<Self> {
        let text = path.to_str()?.replace('/', "\\");
        let root = ROOTS.iter().find(|root| {
            text.get(..root.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(root))
        })?;
        let mut parts = text[root.len()..]
            .split('\\')
            .filter(|part| !part.is_empty());
        let distro = parts.next()?.to_owned();
        let path: String = parts
            .map(|part| format!("/{}", name_in_linux(part)))
            .collect();
        Some(WslPath {
            distro,
            path: if path.is_empty() { "/".into() } else { path },
        })
    }
}

/// The path as the app writes it: `\\wsl.localhost` in place of `\\wsl$`, which is the same. A path
/// that is not in a distro stays as it is.
pub fn usual(path: &Path) -> PathBuf {
    let old = ROOTS[1];
    let text = path.to_string_lossy().replace('/', "\\");
    let start = text.get(..old.len());
    if WslPath::parse(path).is_some() && start.is_some_and(|it| it.eq_ignore_ascii_case(old)) {
        return PathBuf::from(format!("{}{}", ROOTS[0], &text[old.len()..]));
    }
    path.to_owned()
}

/// The path that Linux has for a path in a distro.
pub fn linux_path(path: &Path) -> Option<String> {
    WslPath::parse(path).map(|path| path.path)
}

/// How the app writes the name of a file in Linux.
pub fn name_in_app(name: &str) -> String {
    name.chars()
        .map(|c| {
            if FORBIDDEN.contains(&c) || c < ' ' {
                char::from_u32(SHIFT + u32::from(c)).unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

fn name_in_linux(name: &str) -> String {
    name.chars()
        .map(|c| {
            let before = u32::from(c).checked_sub(SHIFT).and_then(char::from_u32);
            before
                .filter(|before| FORBIDDEN.contains(before) || ('\u{1}'..' ').contains(before))
                .unwrap_or(c)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(path: &str) -> Option<(String, String)> {
        WslPath::parse(Path::new(path)).map(|path| (path.distro, path.path))
    }

    #[test]
    fn a_path_in_a_distro_has_a_path_in_linux() {
        let at = |path: &str| Some(("Ubuntu-24.04".to_owned(), path.to_owned()));
        assert_eq!(
            parse(r"\\wsl.localhost\Ubuntu-24.04\home\me\a b.rs"),
            at("/home/me/a b.rs")
        );
        assert_eq!(parse(r"\\WSL$\Ubuntu-24.04\home\me\"), at("/home/me"));
        assert_eq!(
            parse("//wsl.localhost/Ubuntu-24.04/home/me"),
            at("/home/me")
        );
        assert_eq!(parse(r"\\wsl.localhost\Ubuntu-24.04"), at("/"));
    }

    #[test]
    fn the_old_root_is_written_as_the_new_one() {
        let usual = |path: &str| usual(Path::new(path)).to_str().unwrap().to_owned();
        let new = r"\\wsl.localhost\Ubuntu\home\me\";
        assert_eq!(usual(r"\\WSL$\Ubuntu\home\me\"), new);
        assert_eq!(usual("//wsl$/Ubuntu/home/me/"), new);
        for path in [new, r"C:\wsl$\a", r"\\server\wsl$\a"] {
            assert_eq!(usual(path), path);
        }
    }

    #[test]
    fn other_paths_are_not_in_a_distro() {
        for path in [
            r"C:\dev\wsl.localhost\Ubuntu",
            r"\\server\share\a",
            r"\\wsl.localhost\",
            r"\\wsl.localhost",
            "/home/me",
            "",
            "ééééééé",
        ] {
            assert_eq!(parse(path), None, "{path}");
        }
    }

    #[test]
    fn a_name_that_windows_does_not_allow_comes_back_the_same() {
        let name = "a:b\\c?\u{1}\"é";
        let shown = name_in_app(name);
        assert_eq!(shown, "a\u{f03a}b\u{f05c}c\u{f03f}\u{f001}\u{f022}é");
        assert_eq!(
            parse(&format!(r"\\wsl.localhost\U\{shown}")),
            Some(("U".into(), format!("/{name}")))
        );
        // One that stands for nothing, as an icon of a font, stays.
        assert_eq!(name_in_linux("\u{f0e7}\u{f0}"), "\u{f0e7}\u{f0}");
    }
}
