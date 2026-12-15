//! Sorts processes into the editor itself and the language servers it starts, so the two are
//! measured separately (design document, Risks: "Language servers dominate memory").

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    Editor,
    LanguageServer,
}

/// Lower-case pieces of a command line that mark a language server. VS Code's built-in servers
/// are `jsonServerMain`, `cssServerMain` and `htmlServerMain`. VS Code's own remote server is
/// `server-main.js` (with a hyphen), which must stay `Editor`. Add a marker, with a test, when a
/// benchmark's `sample --table` shows a server listed as `editor`.
const LANGUAGE_SERVER_MARKERS: &[&str] = &[
    "tsserver",
    "typingsinstaller",
    "servermain",
    "eslintserver",
    "language-server",
    "language_server",
    "languageserver",
    "rust-analyzer",
    "intelephense",
    "omnisharp",
    "roslyn",
    // Linters and formatters run as servers, such as `oxlint --lsp` and `oxfmt --lsp`.
    " --lsp",
];

pub fn classify(cmd: &str) -> Category {
    let cmd = cmd.to_ascii_lowercase();
    if LANGUAGE_SERVER_MARKERS
        .iter()
        .any(|marker| cmd.contains(marker))
    {
        Category::LanguageServer
    } else {
        Category::Editor
    }
}

#[cfg(test)]
mod tests {
    use super::{Category, classify};

    #[test]
    fn tsserver_is_a_language_server() {
        let cmd = r"D:\bench\vscode-1.150.0\Code.exe --max-old-space-size=3072 D:\bench\vscode-1.150.0\resources\app\extensions\node_modules\typescript\lib\tsserver.js --serverMode partialSemantic";
        assert_eq!(classify(cmd), Category::LanguageServer);
    }

    #[test]
    fn built_in_json_server_is_a_language_server() {
        let cmd = "/home/u/.vscode-server/bin/c1c08d4b/node /home/u/.vscode-server/bin/c1c08d4b/extensions/json-language-features/server/dist/node/jsonServerMain --node-ipc --clientProcessId=12";
        assert_eq!(classify(cmd), Category::LanguageServer);
    }

    #[test]
    fn tools_started_with_lsp_flag_are_language_servers() {
        for cmd in [
            "node /home/u/project/node_modules/.bin/oxlint --lsp",
            "node /home/u/project/node_modules/.bin/oxfmt --lsp",
        ] {
            assert_eq!(classify(cmd), Category::LanguageServer, "{cmd}");
        }
    }

    #[test]
    fn markers_ignore_case() {
        assert_eq!(
            classify(r"C:\tools\Rust-Analyzer.exe"),
            Category::LanguageServer
        );
    }

    #[test]
    fn vscode_server_and_extension_hosts_are_editor() {
        for cmd in [
            "/home/u/.vscode-server/bin/c1c08d4b/node /home/u/.vscode-server/bin/c1c08d4b/out/server-main.js --host=127.0.0.1 --port=0",
            "/home/u/.vscode-server/bin/c1c08d4b/node --dns-result-order=ipv4first /home/u/.vscode-server/bin/c1c08d4b/out/bootstrap-fork --type=extensionHost",
            r"D:\bench\vscode-1.150.0\Code.exe --type=utility --utility-sub-type=node.mojom.NodeService --lang=en-US",
            r"D:\bench\vscode-1.150.0\Code.exe --type=gpu-process",
        ] {
            assert_eq!(classify(cmd), Category::Editor, "{cmd}");
        }
    }
}
